import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class DateStyleProbe {
    static final Date SAMPLE = new Date(1709210096000L);

    static void show(DateFormat format) throws Exception {
        format.setTimeZone(TimeZone.getTimeZone("UTC"));
        String text = format.format(SAMPLE);
        System.out.println(((SimpleDateFormat) format).toPattern() + "/" + text);
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        show(DateFormat.getInstance());
        show(DateFormat.getDateInstance());
        show(DateFormat.getTimeInstance());
        show(DateFormat.getDateTimeInstance());
        show(DateFormat.getDateInstance(DateFormat.FULL));
        show(DateFormat.getTimeInstance(DateFormat.SHORT));
        show(DateFormat.getDateTimeInstance(DateFormat.LONG, DateFormat.SHORT));
        for (Locale locale : new Locale[]{Locale.US, Locale.FRANCE, Locale.GERMANY, Locale.JAPAN}) {
            for (int date = 0; date < 4; date++) {
                show(DateFormat.getDateInstance(date, locale));
                show(DateFormat.getTimeInstance(date, locale));
                for (int time = 0; time < 4; time++) {
                    show(DateFormat.getDateTimeInstance(date, time, locale));
                }
            }
            DateFormat format = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.MEDIUM, locale);
            format.setTimeZone(TimeZone.getTimeZone("UTC"));
            format.setLenient(false);
            System.out.println(format.parse(format.format(SAMPLE)).getTime());
        }
        try { DateFormat.getDateInstance(-1); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { DateFormat.getDateTimeInstance(-1, 4); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { DateFormat.getTimeInstance(1, null); }
        catch (NullPointerException ex) { System.out.println("null locale"); }
    }
}
