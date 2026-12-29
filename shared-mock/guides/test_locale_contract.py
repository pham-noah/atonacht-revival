import json
from pathlib import Path
import tempfile
import unittest

from locale_contract import (
    GuideValidationError, validate_board, validate_korean_sources,
    validate_markdown, validate_xml,
)


class KoreanGuideContractTests(unittest.TestCase):
    def test_localized_xml_keeps_structure_shortcuts_and_button_actions(self):
        en = '<title>Welcome</title><p>Make a document with <code>⌘ N</code>.</p><p>{{doc:writing}} {{button:OpenLink|https://example.org|Open|blue}}</p><img src="assets/guides/one.jpg" caption="Example image"/>'
        ko = '<title>환영합니다</title><p><code>⌘ N</code>으로 문서를 만드세요.</p><p>{{doc:writing}} {{button:OpenLink|https://example.org|열기|blue}}</p><img src="assets/guides/one.jpg" caption="예제 이미지"/>'
        validate_xml(en, ko, "sample.xml")
        for bad in (
            ko.replace("doc:writing", "doc:tables"),
            ko.replace("OpenLink", "DuplicatePage"),
            ko.replace("example.org", "example.net"),
            ko.replace("⌘ N", "⌘ X"),
            ko.replace("<p><code>", "<h1><code>").replace("</code>으로 문서를 만드세요.</p>", "</code>으로 문서를 만드세요.</h1>"),
            ko.replace("assets/guides/one.jpg", "assets/guides/two.jpg"),
        ):
            with self.assertRaises(GuideValidationError):
                validate_xml(en, bad, "sample.xml")

    def test_unchanged_english_paragraph_is_rejected(self):
        en = "<title>Welcome</title><p>This paragraph has not been translated at all.</p>"
        ko = "<title>환영합니다</title><p>This paragraph has not been translated at all.</p>"
        with self.assertRaisesRegex(GuideValidationError, "unchanged English prose"):
            validate_xml(en, ko, "sample.xml")

    def test_incomplete_bundle_fails_before_generation(self):
        with tempfile.TemporaryDirectory() as root:
            en, ko = Path(root, "en"), Path(root, "ko")
            en.mkdir()
            ko.mkdir()
            (en / "one.xml").write_text("<title>Welcome</title>", encoding="utf-8")
            (en / "two.xml").write_text("<title>More</title>", encoding="utf-8")
            (ko / "one.xml").write_text("<title>환영합니다</title>", encoding="utf-8")
            with self.assertRaisesRegex(GuideValidationError, "two.xml"):
                validate_korean_sources(en, ko, check_assets=False)
            (ko / "two.xml").write_text("<title>더 보기</title>", encoding="utf-8")
            self.assertEqual(validate_korean_sources(en, ko, check_assets=False), 2)

    def test_markdown_and_board_references_are_preserved(self):
        validate_markdown("# Hello\n[link](https://example.org)", "# 안녕하세요\n[링크](https://example.org)", "sample.md")
        with self.assertRaises(GuideValidationError):
            validate_markdown("# Hello\n[link](https://example.org)", "# 안녕하세요\n[링크](https://example.net)", "sample.md")
        en = json.dumps({"elements": [{"type": "text", "text": "Hello"}], "files": {}})
        ko = json.dumps({"elements": [{"type": "text", "text": "안녕하세요"}], "files": {}})
        validate_board(en, ko, "sample.excalidraw")
        with self.assertRaises(GuideValidationError):
            validate_board(en, en, "sample.excalidraw")


if __name__ == "__main__":
    unittest.main()
