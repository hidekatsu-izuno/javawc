import java.text.NumberFormat;
import java.text.spi.NumberFormatProvider;
import java.util.Locale;

public class TextSpiCompactProbe {
    public static void main(String[] args) {
        NumberFormatProvider provider = new TextSpiProbe.Numbers();
        try {
            provider.getCompactNumberInstance(Locale.US, NumberFormat.Style.SHORT);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
