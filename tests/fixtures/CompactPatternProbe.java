import java.text.*;
import java.util.Locale;

public class CompactPatternProbe {
    static final DecimalFormatSymbols US = DecimalFormatSymbols.getInstance(Locale.US);
    static void check(CompactNumberFormat fmt) {
        for (int places : new int[]{0, 2}) {
            fmt.setMaximumFractionDigits(places);
            for (double n : new double[]{0, 12, -12, 998.5, 999.5, 1000, -1000, 1050, 1250,
                    1500, 2000, 2500, 3000, 5500, 12000, 999499, 999500, 999999, 1000000}) {
                System.out.print("[" + fmt.format(n) + "]");
            }
            System.out.println();
        }
        for (long n : new long[]{12, 1000, -1500, 12500, 1000000}) {
            String text = fmt.format(n);
            ParsePosition at = new ParsePosition(0);
            System.out.println(text + "=" + fmt.parse(text, at) + "@" + at.getIndex());
        }
    }
    static void invalid(String[] patterns, String rules) {
        try { new CompactNumberFormat("0", US, patterns, rules); System.out.println("accepted"); }
        catch (RuntimeException ex) { System.out.println(ex.getClass() + " " + ex.getMessage()); }
    }
    public static void main(String[] args) {
        check(new CompactNumberFormat("000", US, new String[0]));
        check(new CompactNumberFormat("#,##0", US, new String[]{"", "", "", "0K", "00K", "000K", "0M"}));
        check(new CompactNumberFormat("0", US, new String[]{"", "", "", "X0'k.';(X0'k.')"}));
        check(new CompactNumberFormat("0", US, new String[]{"", "0'0'"}));
        check(new CompactNumberFormat("0", US, new String[]{"", "", "", "{one:0' 'unit few:0' 'few other:0' 'units}"},
            "one:i = 1;few:n = 2..4"));
        invalid(new String[]{"00x"}, "");
        invalid(new String[]{"0%"}, "");
        invalid(new String[]{"0'bad"}, "");
        invalid(new String[]{null}, "");
        invalid(new String[]{""}, "bad");
        invalid(null, "");
        invalid(new String[]{""}, null);
    }
}
