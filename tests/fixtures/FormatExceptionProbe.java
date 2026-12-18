import java.util.*;
import java.util.Formatter.BigDecimalLayoutForm;

public class FormatExceptionProbe {
    private static void show(IllegalFormatException problem) {
        System.out.println(problem);
        if (problem instanceof DuplicateFormatFlagsException)
            System.out.println(((DuplicateFormatFlagsException) problem).getFlags());
        if (problem instanceof IllegalFormatFlagsException)
            System.out.println(((IllegalFormatFlagsException) problem).getFlags());
        if (problem instanceof UnknownFormatFlagsException)
            System.out.println(((UnknownFormatFlagsException) problem).getFlags());
        if (problem instanceof UnknownFormatConversionException)
            System.out.println(((UnknownFormatConversionException) problem).getConversion());
        if (problem instanceof MissingFormatWidthException)
            System.out.println(((MissingFormatWidthException) problem).getFormatSpecifier());
        if (problem instanceof MissingFormatArgumentException)
            System.out.println(((MissingFormatArgumentException) problem).getFormatSpecifier());
        if (problem instanceof IllegalFormatWidthException)
            System.out.println(((IllegalFormatWidthException) problem).getWidth());
        if (problem instanceof IllegalFormatPrecisionException)
            System.out.println(((IllegalFormatPrecisionException) problem).getPrecision());
        if (problem instanceof IllegalFormatCodePointException)
            System.out.println(((IllegalFormatCodePointException) problem).getCodePoint());
        if (problem instanceof IllegalFormatConversionException) {
            IllegalFormatConversionException ex = (IllegalFormatConversionException) problem;
            System.out.println(ex.getConversion() + "/" + ex.getArgumentClass().getName());
        }
        if (problem instanceof FormatFlagsConversionMismatchException) {
            FormatFlagsConversionMismatchException ex = (FormatFlagsConversionMismatchException) problem;
            System.out.println(ex.getConversion() + "/" + ex.getFlags());
        }
        Throwable cause = new Exception();
        problem.initCause(cause);
        if (problem.getCause() != cause) throw new AssertionError();
    }

    private static void invalid(String format, Object... args) {
        try {
            String.format(Locale.ROOT, format, args);
            throw new AssertionError(format);
        } catch (IllegalFormatException ex) {
            show(ex);
        }
    }

    public static void main(String[] args) throws Exception {
        show(new DuplicateFormatFlagsException("--"));
        show(new IllegalFormatFlagsException(" +"));
        show(new UnknownFormatFlagsException("!"));
        show(new UnknownFormatConversionException("Q"));
        show(new MissingFormatWidthException("%-s"));
        show(new MissingFormatArgumentException("%2$d"));
        show(new IllegalFormatWidthException(Integer.MIN_VALUE));
        show(new IllegalFormatPrecisionException(Integer.MAX_VALUE));
        show(new IllegalFormatCodePointException(-1));
        show(new IllegalFormatConversionException('中', String[].class));
        show(new FormatFlagsConversionMismatchException("#", 'x'));
        invalid("%--s", "x");
        invalid("%+ d", 1);
        invalid("%q");
        invalid("%-s", "x");
        invalid("%2$d", 1);
        invalid("%2n");
        invalid("%.1d", 1);
        invalid("%c", -1);
        invalid("%d", "x");
        invalid("%#s", "x");
        try {
            new IllegalFormatConversionException('x', null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        try {
            new FormatFlagsConversionMismatchException(null, 'x');
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        try {
            new UnknownFormatFlagsException(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        System.out.println(UnknownFormatFlagsException.class.getDeclaredMethod("getFlags").getReturnType());
        System.out.println(IllegalFormatConversionException.class.getDeclaredConstructor(char.class, Class.class).getParameterCount());
        for (BigDecimalLayoutForm form : BigDecimalLayoutForm.values()) {
            System.out.println(form.name() + "/" + form.ordinal());
            if (BigDecimalLayoutForm.valueOf(form.name()) != form) throw new AssertionError();
        }
        BigDecimalLayoutForm.values()[0] = null;
        if (BigDecimalLayoutForm.values()[0] != BigDecimalLayoutForm.SCIENTIFIC) throw new AssertionError();
    }
}
