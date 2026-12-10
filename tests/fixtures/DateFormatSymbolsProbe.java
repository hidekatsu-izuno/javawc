import java.text.DateFormatSymbols;
import java.util.Arrays;
import java.util.Locale;

public final class DateFormatSymbolsProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        for (DateFormatSymbols symbols : new DateFormatSymbols[] {
                DateFormatSymbols.getInstance(), new DateFormatSymbols(),
                new DateFormatSymbols(Locale.JAPAN), DateFormatSymbols.getInstance(Locale.ROOT)
        }) {
            System.out.println(Arrays.toString(symbols.getMonths()));
            System.out.println(Arrays.toString(symbols.getShortMonths()));
            System.out.println(Arrays.toString(symbols.getWeekdays()));
            System.out.println(Arrays.toString(symbols.getShortWeekdays()));
            System.out.println(Arrays.toString(symbols.getAmPmStrings()));
            System.out.println(Arrays.toString(symbols.getEras()));
        }

        DateFormatSymbols original = new DateFormatSymbols(Locale.US);
        DateFormatSymbols copy = (DateFormatSymbols) original.clone();
        String[] months = original.getMonths();
        months[0] = "custom";
        System.out.println(original.getMonths()[0] + ":" + copy.getMonths()[0]);
        original.setMonths(months);
        months[0] = "changed";
        System.out.println(original.getMonths()[0] + ":" + copy.getMonths()[0]);
        copy.setWeekdays(new String[] { "", "weekday" });
        copy.setShortWeekdays(new String[] { "", "short weekday" });
        copy.setShortMonths(new String[] { "short month" });
        copy.setAmPmStrings(new String[] { "morning", "evening" });
        copy.setEras(new String[] { "before", "after" });
        System.out.println(copy.getWeekdays()[1] + ":" + copy.getShortWeekdays()[1]);
        System.out.println(copy.getShortMonths()[0] + ":" + copy.getAmPmStrings()[0] + ":" + copy.getEras()[1]);
        try {
            original.setMonths(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        System.out.println(original.getMonths()[0]);
    }
}
