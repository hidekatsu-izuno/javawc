import java.text.DateFormat;
import java.text.FieldPosition;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

public class DateFormatProbe {
    public static void main(String[] args) {
        Date date = new Date(994263536235L);
        String pattern = "yyyy-MM-dd'T'HH:mm:ss.SSS XXX EEEE MMMM G 'o''clock'";
        SimpleDateFormat us = new SimpleDateFormat(pattern, Locale.US);
        System.out.println(us.format(date));
        System.out.println(us.format(Long.valueOf(date.getTime())));
        System.out.println(us.toPattern());
        System.out.println(new SimpleDateFormat("yyyyMMdd_HHmmss").format(date));
        System.out.println(new SimpleDateFormat().format(date));
        System.out.println(new SimpleDateFormat("EEEE d MMMM yyyy HH 'h' mm", Locale.FRANCE).format(date));
        System.out.println(new SimpleDateFormat("YYYY-'W'ww-u W D F", Locale.US).format(new Date(1577664000000L)));
        System.out.println(new SimpleDateFormat("YYYY-'W'ww-u W D F", Locale.FRANCE).format(new Date(1577664000000L)));
        System.out.println(new SimpleDateFormat("yyyy-MM-dd G E D").format(new Date(-12219379200000L)));

        FieldPosition year = new FieldPosition(DateFormat.YEAR_FIELD);
        StringBuffer result = new StringBuffer("now: ");
        System.out.println(us.format(date, result, year) == result);
        System.out.println(result);
        System.out.println(year.getBeginIndex() + " " + year.getEndIndex());
        us.applyPattern("dd MMM ''yy h:mm a Z");
        System.out.println(us.format(date));
        try { us.applyPattern("yyyy-q"); } catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        System.out.println(us.toPattern());
        try { new SimpleDateFormat("yyyy 'literal"); } catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }

        Date copy = (Date) date.clone();
        System.out.println(copy.equals(date) + " " + (copy.hashCode() == date.hashCode()));
        copy.setTime(-1);
        System.out.println(copy.before(date) + " " + date.after(copy) + " " + copy.compareTo(date));
        System.out.println(copy);
        System.out.println(date);
    }
}
