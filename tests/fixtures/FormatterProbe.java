import java.math.BigInteger;
import java.util.FormatFlagsConversionMismatchException;
import java.util.IllegalFormatConversionException;
import java.util.IllegalFormatException;
import java.util.Locale;

public class FormatterProbe {
    static int rendered;
    static int hashed;

    static class Value {
        public String toString() { return "object" + (++rendered); }
        public int hashCode() { hashed++; return 171; }
    }

    static void invalid(String format, Object... args) {
        try {
            System.out.println(String.format(format, args));
        } catch (IllegalFormatException ex) {
            System.out.println(ex.getClass().getName() + " " + ex.getMessage());
            if (ex instanceof IllegalFormatConversionException) {
                IllegalFormatConversionException conversion = (IllegalFormatConversionException) ex;
                System.out.println(conversion.getConversion() + " " + conversion.getArgumentClass().getName());
            }
            if (ex instanceof FormatFlagsConversionMismatchException) {
                FormatFlagsConversionMismatchException mismatch = (FormatFlagsConversionMismatchException) ex;
                System.out.println(mismatch.getConversion() + " " + mismatch.getFlags());
            }
        }
    }

    public static void main(String[] args) {
        System.out.print(String.format("%2$s %s %<s %1$s %s [%5%]%n", "a", "b"));
        Value value = new Value();
        System.out.println(String.format("%.4s %1$-8s %1$h %1$H %1$b |%2$B| %3$s %3$b", value, false, null));
        System.out.println(rendered + ":" + hashed);
        System.out.println(String.format("%s %d %b", (Object[]) null));
        System.out.println(String.format("%c %C %c", 128514, 'ß', 'λ'));

        System.out.println(String.format("%+06d %(,d %#04x %#o %X", 17, -123456, (byte) -1, 17, (short) -1));
        BigInteger big = new BigInteger("-18446744073709551617");
        System.out.println(String.format("%(,d %+#x %(#o", big, big, big));
        System.out.println(String.format(Locale.FRANCE, "%(,.2f %,.0f %+09.2f", -6217.585, 12345.5, 1.125));
        System.out.println(String.format(new Locale("tr", "TR"), "%S %,.2f", "çiçek", 2718.25));
        System.out.println(String.format((Locale) null, "%+(12.3g %e %A %.1a", -897654.0, 0.225, 1.125, 1.625));
        System.out.println(String.format("%g %g %g %f %.0f %.2f", 0.0000123, 456.02, 1.0e6, -0.0, 8.5, Float.NaN));
        System.out.println(String.format(Locale.ROOT, "%.3e|%.1a|%020.3a", Double.MIN_VALUE, Double.MIN_VALUE, 0.5));

        invalid("%s %q", value, value);
        System.out.println(rendered);
        invalid("%2$10s", value);
        invalid("%<s", value);
        invalid("%-0d", 1);
        invalid("%--2s", value);
        invalid("%2.1d", 1);
        invalid("%+x", 1);
        invalid("%+s", value);
        invalid("%#s", value);
        invalid("%d", value);
        invalid("%c", -1);
    }
}
