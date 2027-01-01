"""F6e.1a: isolated SQLite engine characterization; no Absoluta adapter.

Run with Python 3.12+ and built-in sqlite3 (SQLite >= 3.37). Uses only
fresh temporary files and synthetic data. This is not a performance benchmark,
Rust-driver validation, PostgreSQL evidence, or a production SQL schema.
"""
import json
import platform
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path

SCHEMA = """
CREATE TABLE probe_scope (id INTEGER PRIMARY KEY) STRICT;
CREATE TABLE probe_item (
    scope_id INTEGER NOT NULL REFERENCES probe_scope(id),
    id INTEGER NOT NULL CHECK (id > 0),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    name_utf8 BLOB NOT NULL CHECK (length(name_utf8) > 0),
    quantity INTEGER NOT NULL CHECK (quantity >= 0),
    PRIMARY KEY (scope_id, id),
    UNIQUE (scope_id, ordinal)
) STRICT;
INSERT INTO probe_scope (id) VALUES (1), (2);
"""
INSERT = "INSERT INTO probe_item VALUES (?, ?, ?, ?, ?)"
LIST = """SELECT id, ordinal, name_utf8, quantity FROM probe_item
          WHERE scope_id = ? ORDER BY ordinal"""


def connect(path):
    conn = sqlite3.connect(path, isolation_level=None, timeout=0.05)
    conn.execute("PRAGMA foreign_keys = ON")
    conn.execute("PRAGMA synchronous = FULL")
    return conn


class Characterization(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory(prefix="abs-persistence-")
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "probe.sqlite3"
        self.conn = connect(self.path)
        self.addCleanup(self.conn.close)
        self.assertEqual(self.conn.execute("PRAGMA journal_mode = WAL").fetchone()[0], "wal")
        self.conn.executescript(SCHEMA)

    def rows(self, scope=1, conn=None):
        return (conn or self.conn).execute(LIST, (scope,)).fetchall()

    def add(self, product_id=1, ordinal=0, name=b"Caderno", qty=4, scope=1):
        self.conn.execute(INSERT, (scope, product_id, ordinal, name, qty))

    def test_commit_and_reopen(self):
        self.conn.execute("BEGIN IMMEDIATE")
        self.add()
        self.conn.execute("COMMIT")
        self.conn.close()
        other = connect(self.path)
        self.addCleanup(other.close)
        self.assertEqual(self.rows(conn=other), [(1, 0, b"Caderno", 4)])

    def test_explicit_rollback(self):
        self.add()
        self.conn.execute("BEGIN IMMEDIATE")
        self.conn.execute("DELETE FROM probe_item WHERE scope_id = ?", (1,))
        self.add(2, name=b"Caneta")
        self.conn.execute("ROLLBACK")
        self.assertEqual(self.rows(), [(1, 0, b"Caderno", 4)])

    def test_failed_statement_requires_explicit_rollback(self):
        self.add()
        self.conn.execute("BEGIN IMMEDIATE")
        self.conn.execute("UPDATE probe_item SET quantity = ? WHERE scope_id = ? AND id = ?", (9, 1, 1))
        with self.assertRaises(sqlite3.IntegrityError):
            self.add(1, 1)
        # Failure of a statement does not necessarily undo previous statements.
        self.assertEqual(self.rows()[0][3], 9)
        self.conn.execute("ROLLBACK")
        self.assertEqual(self.rows()[0][3], 4)

    def test_constraints_and_foreign_key(self):
        self.add()
        invalid = [(1, 1, 1, b"dup", 0), (1, 2, 0, b"dup ordinal", 0),
                   (1, 0, 1, b"bad id", 0), (1, 2, 1, b"", 0),
                   (1, 2, 1, b"negative", -1), (3, 2, 1, b"unknown scope", 0)]
        for row in invalid:
            with self.subTest(row=row), self.assertRaises(sqlite3.IntegrityError):
                self.conn.execute(INSERT, row)
        self.assertEqual(len(self.rows()), 1)

    def test_parameter_binding_and_utf8_bytes(self):
        # An unusual string stays data; PostgreSQL text cannot store NUL,
        # so an exact UTF-8 byte field is a candidate to test separately.
        name = "ação '\\ \x00 café 🚀".encode("utf-8")
        self.add(name=name)
        self.assertEqual(self.rows()[0][2].decode("utf-8"), name.decode("utf-8"))
        self.assertEqual(self.conn.execute("SELECT count(*) FROM probe_item").fetchone()[0], 1)

    def test_scope_and_order_explicit(self):
        self.add(99, ordinal=0)
        self.add(2, ordinal=1)
        self.add(99, ordinal=0, scope=2, name=b"Outro")
        self.assertEqual([item[0] for item in self.rows()], [99, 2])
        self.conn.execute("DELETE FROM probe_item WHERE scope_id = ? AND id = ?", (1, 99))
        self.assertEqual(self.rows(2), [(99, 0, b"Outro", 4)])

    def test_strict_integer_coercion_still_exists(self):
        # SQL storage types alone do not enforce Absoluta's exact input types.
        self.add(qty="7")
        self.assertEqual(self.conn.execute("SELECT typeof(quantity), quantity FROM probe_item").fetchone(), ("integer", 7))

    def test_wal_reader_and_contending_writer(self):
        self.add()
        other = connect(self.path)
        self.addCleanup(other.close)
        self.conn.execute("BEGIN IMMEDIATE")
        try:
            self.conn.execute("UPDATE probe_item SET quantity = ? WHERE scope_id = ? AND id = ?", (9, 1, 1))
            self.assertEqual(self.rows(conn=other)[0][3], 4)
            # Even writing a different scope competes for SQLite's writer slot.
            with self.assertRaises(sqlite3.OperationalError) as raised:
                other.execute(INSERT, (2, 1, 0, b"Outro", 1))
            self.assertEqual(raised.exception.sqlite_errorcode & 0xFF, sqlite3.SQLITE_BUSY)
        finally:
            self.conn.execute("ROLLBACK")
        other.execute(INSERT, (2, 1, 0, b"Outro", 1))
        self.assertEqual(len(self.rows(2, other)), 1)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Characterization)
    names = [case.id().rsplit(".", 1)[-1] for case in suite]
    result = unittest.TextTestRunner(stream=sys.stderr, verbosity=2).run(suite)
    print(json.dumps({"engine": "SQLite (Python stdlib)", "sqlite_version": sqlite3.sqlite_version,
                      "python": platform.python_version(), "platform": platform.platform(),
                      "tests": names, "run": result.testsRun, "failures": len(result.failures),
                      "errors": len(result.errors), "skips": len(result.skipped),
                      "passed": result.wasSuccessful()}, ensure_ascii=False, indent=2))
    sys.exit(0 if result.wasSuccessful() else 1)
