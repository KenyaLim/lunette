import datetime as dt
from pathlib import Path
import runpy
import unittest

agenda = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src/agenda.py"))


class Schedule(unittest.TestCase):
    def rows(self, fields):
        raw = f"BEGIN:VEVENT\r\nUID:test\r\nSUMMARY:Test\r\n{fields}\r\nEND:VEVENT\r\n"
        event = agenda["ICalGLib"].Component.new_from_string(raw)
        rows = []
        agenda["append_event"](rows, dt.datetime(2026, 1, 1), event,
                               event.get_dtstart(), event.get_dtend())
        return rows

    def test_no_status(self):
        self.assertEqual(self.rows("DTSTART:20260101T090000\r\nDTEND:20260101T100000"),
                         [["2026-01-01", "09:00", "Test"]])

    def test_midnight_exclusive(self):
        self.assertEqual(self.rows("DTSTART:20260101T230000\r\nDTEND:20260103T000000"),
                         [["2026-01-01", "23:00", "Test"], ["2026-01-02", "Berlanjut", "Test"]])

    def test_named_zone(self):
        at = dt.datetime(2026, 1, 3, 16, tzinfo=dt.timezone.utc).astimezone()
        self.assertEqual(self.rows("DTSTART;TZID=America/New_York:20260103T110000\r\nDTEND;TZID=America/New_York:20260103T111000")[0],
                         [at.date().isoformat(), at.strftime("%H:%M"), "Test"])

    def test_utc(self):
        at = dt.datetime(2026, 1, 3, 23, tzinfo=dt.timezone.utc).astimezone()
        self.assertEqual(self.rows("DTSTART:20260103T230000Z\r\nDTEND:20260103T231000Z")[0],
                         [at.date().isoformat(), at.strftime("%H:%M"), "Test"])

    def test_cancelled(self):
        self.assertEqual(self.rows("STATUS:CANCELLED\r\nDTSTART:20260101T090000\r\nDTEND:20260101T100000"), [])

    def test_all_day(self):
        self.assertEqual(self.rows("DTSTART;VALUE=DATE:20260102\r\nDTEND;VALUE=DATE:20260104"),
                         [["2026-01-02", "Seharian", "Test"], ["2026-01-03", "Seharian", "Test"]])


if __name__ == "__main__":
    unittest.main()
