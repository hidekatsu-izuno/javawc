import java.text.DecimalFormatSymbols;
import java.util.Locale;

public final class DecimalSymbolsProbe {
    private static final class Derived extends DecimalFormatSymbols {
        private Derived(Locale locale) {
            super(locale);
        }
    }

    private static void print(DecimalFormatSymbols symbols) {
        System.out.println((int) symbols.getZeroDigit() + ":" + (int) symbols.getDecimalSeparator()
                + ":" + (int) symbols.getGroupingSeparator() + ":" + (int) symbols.getMinusSign()
                + ":" + (int) symbols.getMonetaryDecimalSeparator() + ":" + (int) symbols.getPercent()
                + ":" + (int) symbols.getPerMill() + ":" + symbols.getDigit()
                + ":" + symbols.getPatternSeparator());
        System.out.println(symbols.getInfinity() + ":" + symbols.getNaN() + ":"
                + symbols.getCurrencySymbol() + ":" + symbols.getInternationalCurrencySymbol()
                + ":" + symbols.getExponentSeparator());
    }

    public static void main(String[] args) {
        print(new DecimalFormatSymbols(Locale.ROOT));
        print(DecimalFormatSymbols.getInstance(Locale.FRANCE));
        print(DecimalFormatSymbols.getInstance(new Locale("ar", "EG")));
        print(DecimalFormatSymbols.getInstance());
        Derived source = new Derived(Locale.US);
        DecimalFormatSymbols copy = (DecimalFormatSymbols) source.clone();
        System.out.println(copy.getClass() == Derived.class && copy != source);
        copy.setZeroDigit('A');
        copy.setGroupingSeparator('_');
        copy.setDecimalSeparator(':');
        copy.setMinusSign('~');
        copy.setMonetaryDecimalSeparator('|');
        copy.setPercent('p');
        copy.setPerMill('m');
        copy.setDigit('?');
        copy.setPatternSeparator('!');
        copy.setInfinity("infinite");
        copy.setNaN("nonnumeric");
        copy.setCurrencySymbol("cash");
        copy.setExponentSeparator("exp");
        print(copy);
        print(source);
        copy.setZeroDigit('\ud800');
        try {
            copy.setNaN(null);
            System.out.println((int) copy.getZeroDigit() + ":" + (copy.getNaN() == null));
        } catch (NullPointerException expected) {
            System.out.println((int) copy.getZeroDigit() + ":" + copy.getNaN());
        }
        try {
            copy.setExponentSeparator(null);
            throw new AssertionError("Accepted null exponent separator");
        } catch (NullPointerException expected) {
            System.out.println(copy.getExponentSeparator());
        }
    }
}
