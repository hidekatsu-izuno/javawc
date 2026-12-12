import java.text.DecimalFormat;
import java.text.NumberFormat;
import java.util.Locale;

public class DecimalSettingsProbe {
    static void show(NumberFormat format) {
        System.out.println(format.getMinimumIntegerDigits() + ".." + format.getMaximumIntegerDigits()
                + "/" + format.getMinimumFractionDigits() + ".." + format.getMaximumFractionDigits()
                + "/" + format.isGroupingUsed() + "/" + format.format(12345.625));
    }

    public static void main(String[] args) throws Exception {
        NumberFormat currency = NumberFormat.getCurrencyInstance(Locale.US);
        show(currency);
        currency.setMaximumFractionDigits(1);
        show(currency);
        currency.setMinimumFractionDigits(4);
        show(currency);
        DecimalFormat copy = (DecimalFormat) currency.clone();
        copy.setMaximumIntegerDigits(3);
        show(copy);
        copy.setMinimumIntegerDigits(7);
        show(copy);
        copy.setGroupingUsed(false);
        show(copy);
        show(currency);
        copy.applyPattern("#,##0.##");
        show(copy);
        copy.setGroupingSize(2);
        System.out.println(copy.getGroupingSize() + "/" + copy.format(1234567));
        copy.setDecimalSeparatorAlwaysShown(true);
        System.out.println(copy.isDecimalSeparatorAlwaysShown() + "/" + copy.format(123));
        copy.setGroupingUsed(false);
        System.out.println(copy.parse("1,234"));
        copy.setMaximumFractionDigits(-1);
        show(copy);
    }
}
