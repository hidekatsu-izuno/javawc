import com.fasterxml.jackson.core.io.BigDecimalParser;
import java.math.BigDecimal;

public final class JacksonDecimalProbe {
    public static void main(String[] args) {
        String input = "+1234567890123456789.0012233";
        BigDecimal value = BigDecimalParser.parse(input);
        System.out.println(value + " " + value.scale() + " " + value.precision());
        char[] wrapped = ("xx" + input + "yy").toCharArray();
        System.out.println(BigDecimalParser.parse(wrapped, 2, input.length()).equals(value));
        System.out.println(value.add(BigDecimalParser.parse("-.1012233")).toPlainString());

        StringBuilder longInput = new StringBuilder();
        for (int index = 0; index < 80; index++) {
            longInput.append("1234567890");
        }
        longInput.append(".00700");
        BigDecimal large = BigDecimalParser.parse(longInput.toString());
        System.out.println(large.precision() + " " + large.scale() + " " + large.hashCode());
        System.out.println(longInput.toString().equals(large.toPlainString()));

        try {
            BigDecimalParser.parse("0x1");
        } catch (NumberFormatException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
