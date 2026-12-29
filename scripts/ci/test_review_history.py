import unittest
import io
import zipfile
from review_history import inspect_bytes


class ReviewTests(unittest.TestCase):
    def test_patterns_do_not_return_values(self):
        key = b"AIza" + b"A" * 35
        self.assertEqual(inspect_bytes(key), ({"google-api-key"}, set()))

    def test_archive_is_inspected_without_extraction(self):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, "w") as z:
            z.writestr("../not-extracted", b"gh" + b"p_" + b"A" * 36)
        self.assertIn("github-token", inspect_bytes(stream.getvalue())[0])

    def test_malformed_archive_is_not_clean(self):
        self.assertIn("unreadable-archive", inspect_bytes(b"PK\x03\x04" + b"broken")[1])

    def test_privacy(self):
        self.assertIn("windows-user-path", inspect_bytes(b"C:\\Users\\Example\\file")[0])

    def test_names_and_placeholders_not_credentials(self):
        self.assertEqual(inspect_bytes(b"GEMINI_API_KEY sk-example OPENAI_API_KEY")[0], set())


if __name__ == "__main__":
    unittest.main()
