import java.text.ParsePosition;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class LegacyZonePreferenceProbe {
    private static void parse(String configured, String preferred, String label) {
        TimeZone.setDefault(TimeZone.getTimeZone(preferred));
        SimpleDateFormat parser = new SimpleDateFormat("yyyy-MM-dd HH:mm z", Locale.US);
        parser.setTimeZone(TimeZone.getTimeZone(configured));
        ParsePosition position = new ParsePosition(0);
        Date result = parser.parse("2040-01-01 12:30 " + label + " tail", position);
        System.out.println(configured + " " + preferred + " " + label + " " +
                (result == null ? "null" : Long.toString(result.getTime())) + " " +
                parser.getTimeZone().getID() + " " + position.getIndex());
    }
    public static void main(String[] args) {
        TimeZone original = TimeZone.getDefault();
        try {
            parse("Asia/Shanghai", "America/Chicago", "CST");
            parse("America/Chicago", "Asia/Shanghai", "CST");
            parse("UTC", "Asia/Shanghai", "CST");
            parse("UTC", "America/Havana", "CST");
            parse("UTC", "Asia/Kolkata", "IST");
            parse("Asia/Jerusalem", "Asia/Kolkata", "IST");
            parse("UTC", "Europe/Dublin", "IST");
            parse("America/Chicago", "UTC", "Central Daylight Time");
            parse("Asia/Shanghai", "UTC", "GMT+02:30");
        } finally {
            TimeZone.setDefault(original);
        }
    }
}
