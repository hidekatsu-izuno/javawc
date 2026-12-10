import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class DateFormatTimeZoneProbe {
    public static void main(String[] args) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        Date epoch = new Date(0);
        Date summer = new Date(1593561600000L);
        SimpleDateFormat formatter = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss z Z XXX", Locale.US);
        DateFormat base = formatter;
        System.out.println("default=" + base.getTimeZone().getID() + "," + base.format(epoch));
        TimeZone eastern = TimeZone.getTimeZone("America/New_York");
        base.setTimeZone(eastern);
        System.out.println("winter=" + base.format(epoch));
        System.out.println("summer=" + base.format(summer));
        System.out.println("calendar=" + (base.getTimeZone() == eastern) + "," +
                (base.getCalendar().getTimeZone() == eastern) + "," +
                (base.getCalendar().getTimeInMillis() == summer.getTime()));
        Calendar alternate = Calendar.getInstance(TimeZone.getTimeZone("GMT+05:45"));
        base.setCalendar(alternate);
        base.setLenient(false);
        System.out.println("calendar-replace=" + (base.getCalendar() == alternate) + "," +
                alternate.isLenient() + "," + base.isLenient() + "," + base.format(epoch));
        formatter.applyPattern("HH:mm:ss Z");
        System.out.println("apply=" + base.format(epoch));
        alternate.getTimeZone().setRawOffset(-(3 * 3600 + 15 * 60) * 1000);
        System.out.println("zone-change=" + base.format(epoch));
        base.setTimeZone(null);
        System.out.println("null-zone=" + (base.getTimeZone() == null));
        try {
            base.format(epoch);
        } catch (NullPointerException expected) {
            System.out.println("null-format=" + expected.getClass().getSimpleName());
        }
    }
}
