import java.text.DateFormat;
import java.text.Format;
import java.text.ParseException;
import java.text.ParsePosition;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public final class DateFormatParseProbe {
    private static SimpleDateFormat formatter(String pattern, String zone, boolean lenient) {
        SimpleDateFormat date = new SimpleDateFormat(pattern, Locale.US);
        date.setTimeZone(TimeZone.getTimeZone(zone));
        date.setLenient(lenient);
        return date;
    }

    private static void positioned(String label, DateFormat dates, int start, String value) {
        ParsePosition position = new ParsePosition(start);
        position.setErrorIndex(99);
        Date date = dates.parse(value, position);
        System.out.println(label + "=" + (date == null ? "-" : date.getTime()) + ":"
            + position.getIndex() + ":" + position.getErrorIndex() + ":" + dates.getTimeZone().getID());
    }

    public static void main(String[] args) throws ParseException {
        SimpleDateFormat http = formatter("EEE, dd MMM yyyy HH:mm:ss z", "America/New_York", false);
        positioned("gmt", http, 2, "x Thu, 01 Jan 1970 00:00:00 GMT trailing");
        positioned("different-weekday", http, 0, "Tue, 01 Jan 1970 00:00:00 GMT");
        positioned("long-names", http, 0, "Thursday, 01 January 1970 00:00:00 gmt");
        positioned("bad-zone", http, 0, "Thu, 01 Jan 1970 00:00:00 GMT+0135");
        positioned("numeric-zone", http, 0, "Thu, 01 Jan 1970 00:00:00 GMT+05:30");
        positioned("pacific-zone", http, 0, "Thu, 01 Jan 1970 00:00:00 PST");
        TimeZone pacific = http.getTimeZone();
        positioned("same-zone", http, 0, "Thu, 01 Jan 1970 00:00:00 PDT");
        System.out.println("same-zone-identity=" + (pacific == http.getTimeZone()));
        positioned("japan-long", http, 0, "Sun, 01 Jan 2040 12:30:45 Japan Standard Time");
        positioned("newfoundland-long", http, 0, "Sun, 01 Jan 2040 12:30:45 Newfoundland Standard Time");
        positioned("utc-zone", http, 0, "Thu, 01 Jan 1970 00:00:00 UTC");
        for (String name : new String[] {
                "Nepal Time", "India Standard Time", "Lord Howe Daylight Time", "Lord Howe Standard Time",
                "Chatham Standard Time", "Chatham Daylight Time", "Marquesas Time", "South Africa Standard Time"}) {
            positioned(name, formatter("yyyy-MM-dd HH:mm:ss z", "GMT", false), 0, "2040-01-01 12:30:45 " + name);
        }
        Format generic = http;
        System.out.println("object=" + ((Date) generic.parseObject("Thu, 01 Jan 1970 00:00:01 GMT")).getTime());

        SimpleDateFormat date = formatter("yyyy-MM-dd", "GMT", false);
        positioned("strict", date, 0, "2020-02-30");
        date.setLenient(true);
        positioned("lenient", date, 0, "2020-02-30");
        positioned("unicode-decimal", date, 0, "٢٠٠٠-٠١-٠٢");
        positioned("julian", date, 0, "1582-10-04");
        positioned("whitespace", date, 0, " 2000- 01- 02");
        positioned("literal", date, 0, "2000x01-02");
        positioned("past-end", date, 20, "2000-01-02");
        try {
            date.parse("bad input");
        } catch (ParseException e) {
            System.out.println("parse-exception=" + e.getMessage() + ":" + e.getErrorOffset());
        }
        try {
            date.parse("2000-01-02", new ParsePosition(-1));
        } catch (StringIndexOutOfBoundsException e) {
            System.out.println("negative-start=StringIndexOutOfBoundsException");
        }

        SimpleDateFormat pivot = formatter("yy-MM-dd HH:mm:ss", "GMT", false);
        Date start = new Date(-631108800000L);
        pivot.set2DigitYearStart(start);
        start.setTime(0);
        positioned("century-before", pivot, 0, "50-01-01 11:59:59");
        positioned("century-after", pivot, 0, "50-01-01 12:00:00");
        pivot.applyPattern("yyMMddHHmmss");
        positioned("century-adjacent", pivot, 0, "490101120000");
        positioned("century-adjacent-invalid", pivot, 0, "49xx01120000");
        Date exposed = pivot.get2DigitYearStart();
        exposed.setTime(0);
        System.out.println("century-copy=" + pivot.get2DigitYearStart().getTime());

        SimpleDateFormat offset = formatter("yyyy-MM-dd'T'HH:mm:ss.SSSXXX", "GMT", false);
        positioned("iso", offset, 0, "2000-01-02T03:04:05.067-08:45suffix");
        positioned("iso-z", offset, 0, "2000-01-02T03:04:05.067Z");
        positioned("iso-invalid", offset, 0, "2000-01-02T03:04:05.067+03:6x");
        SimpleDateFormat week = formatter("YYYY-'W'ww-u", "GMT", false);
        positioned("week", week, 0, "2020-W01-7");

        SimpleDateFormat spring = formatter("yyyy-MM-dd HH:mm", "America/New_York", false);
        positioned("dst-gap-strict", spring, 0, "2024-03-10 02:30");
        spring.setLenient(true);
        positioned("dst-gap-lenient", spring, 0, "2024-03-10 02:30");
        positioned("dst-overlap", spring, 0, "2024-11-03 01:30");
    }
}
