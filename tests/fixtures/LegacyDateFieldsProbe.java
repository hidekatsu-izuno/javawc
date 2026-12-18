import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

@SuppressWarnings("deprecation")
public final class LegacyDateFieldsProbe {
    static void show(Date value) {
        System.out.println(value.getTime() + " " + value.getYear() + "/" + value.getMonth()
                + "/" + value.getDate() + " " + value.getDay() + " " + value.getHours()
                + ":" + value.getMinutes() + ":" + value.getSeconds() + " "
                + value.getTimezoneOffset() + " " + value.toGMTString());
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        for (String name : new String[]{"UTC", "GMT+05:30", "America/New_York"}) {
            TimeZone.setDefault(TimeZone.getTimeZone(name));
            show(new Date(-1L));
            show(new Date(100, 1, 29));
            show(new Date(124, 2, 10, 2, 30));
            show(new Date(124, 10, 3, 1, 30, 45));
            show(new Date(125, -14, 34, -25, 90, 61));
            show(new Date(Date.UTC(124, 13, 0, 25, -1, 0)));
            Date value = new Date(124, 0, 31);
            value.setMonth(1);
            Date copy = (Date) value.clone();
            value.setDate(15);
            show(value);
            show(copy);
            copy.setDate(15);
            show(copy);
            value.setTime(-123L);
            value.setYear(120);
            value.setHours(48);
            value.setMinutes(-14);
            value.setSeconds(63);
            show(value);
            value.setMonth(24);
            value.setTime(0L);
            value.setDate(1);
            show(value);
            System.out.println(value.toLocaleString());
            Calendar cal = Calendar.getInstance();
            cal.setTime(value);
            show(cal.getTime());
        }
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        show(new Date(-318, 9, 4));
        show(new Date(-318, 9, 10));
        show(new Date(-400, 1, 29));
        show(new Date(0L));
        show(Date.from(java.time.Instant.ofEpochMilli(-1234L)));
        java.sql.Timestamp ts = java.sql.Timestamp.valueOf("2024-01-31 02:03:04.123456789");
        ts.setMonth(1);
        ts.setDate(24);
        System.out.println(ts + " " + ts.toInstant() + " " + ts.getTime() + " " + ts.getNanos());
    }
}
