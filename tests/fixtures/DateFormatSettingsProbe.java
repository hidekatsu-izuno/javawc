import java.text.DateFormatSymbols;
import java.text.NumberFormat;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public class DateFormatSettingsProbe {
    static final class Formatter extends SimpleDateFormat {
        Formatter() { super("yyyy", Locale.US); }
        boolean uses(NumberFormat n) { return numberFormat == n; }
    }

    public static void main(String[] args) throws Exception {
        DateFormatSymbols symbols = new DateFormatSymbols(Locale.US);
        symbols.setLocalPatternChars("GQMdkHmsSEDFwWahKzZYuXL");
        String[] months = symbols.getMonths();
        months[0] = "First";
        symbols.setMonths(months);
        String[][] zones = {{"UTC", "Long UTC", "UTC", "Long Summer", "Summer"}};
        symbols.setZoneStrings(zones);
        zones[0][1] = "changed";
        symbols.getZoneStrings()[0][1] = "changed";
        System.out.println(symbols.getZoneStrings()[0][1]);
        DateFormatSymbols copy = (DateFormatSymbols) symbols.clone();
        System.out.println(copy.equals(symbols) && copy.hashCode() == symbols.hashCode());
        SimpleDateFormat f = new SimpleDateFormat("MMMM d yyyy", symbols);
        f.setTimeZone(TimeZone.getTimeZone("UTC"));
        symbols.setMonths(new DateFormatSymbols(Locale.US).getMonths());
        System.out.println(!symbols.equals(copy));
        System.out.println(f.format(new Date(0)));
        System.out.println(f.parse("First 1 1970").getTime());
        System.out.println(f.toLocalizedPattern());
        f.applyLocalizedPattern("QQQQ 'Q' MMMM");
        System.out.println(f.toPattern());
        System.out.println(f.getDateFormatSymbols().getLocalPatternChars());
        SimpleDateFormat other = (SimpleDateFormat) f.clone();
        System.out.println(other.equals(f) && other.hashCode() == f.hashCode());
        System.out.println(other.getNumberFormat() != f.getNumberFormat());
        other.setDateFormatSymbols(symbols);
        System.out.println(!other.equals(f));
        Formatter fmt = new Formatter();
        NumberFormat n = NumberFormat.getIntegerInstance(Locale.US);
        fmt.setNumberFormat(n);
        System.out.println(fmt.uses(n) && fmt.getNumberFormat() == n);
    }
}
