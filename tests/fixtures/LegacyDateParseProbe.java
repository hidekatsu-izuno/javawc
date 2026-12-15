import java.util.Date;
import java.util.TimeZone;

@SuppressWarnings("deprecation")
public class LegacyDateParseProbe {
    private static void parse(String input) {
        try {
            long result = Date.parse(input);
            System.out.println(input + " / " + result + " / " + (new Date(input).getTime() == result));
        } catch (IllegalArgumentException e) {
            System.out.println(input + " / " + e.getClass().getName());
        }
    }

    public static void main(String[] args) {
        TimeZone saved = TimeZone.getDefault();
        try {
            TimeZone.setDefault(TimeZone.getTimeZone("GMT+09:00"));
            for (String input : new String[]{
                    "Thu, 01 Jan 1970 00:00:00 GMT", "Jan 1 1970 01:00 GMT+1",
                    "1 Jan 1970 5:30 AM +0530", "DEC 31 1969 4:00 PM PST",
                    "1 Jan 1970 12:00 AM", "01/01/70", "02/29/00 UTC",
                    "2024/02/30 25:61:02", "01-Jan-2024 (a (nested) note) 23:59:59-0330",
                    "30 Ju 2024 EDT", "1 Jan 1500 GMT", "1 Jan 1582 GMT",
                    null, "", "1970-01-01", "Jan 1 1970 13:00 PM", "1 jan feb 1970",
                    "01 Jan 1970 GMT+1+2", "1 Jan 1970 unknown"})
                parse(input);
            TimeZone.setDefault(TimeZone.getTimeZone("GMT-03:30"));
            parse("1 Jan 1970 12:00 AM");
            parse("1 Jan 1970 12:00 AM UTC");
        } finally {
            TimeZone.setDefault(saved);
        }
    }
}
