import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.valueextraction.*;
import java.util.*;

public class ValidationUnwrapProbe {
    static class Price { Integer cents; Price(Integer value) { cents = value; } }
    static class Label { String text; Label(String value) { text = value; } }
    @UnwrapByDefault
    public static class PriceReader implements ValueExtractor<@ExtractedValue(type=Integer.class) Price> {
        public void extractValues(Price box, ValueReceiver out) { out.value(null, box.cents); }
    }
    public static class LabelReader implements ValueExtractor<@ExtractedValue(type=String.class) Label> {
        public void extractValues(Label box, ValueReceiver out) { out.value(null, box.text); }
    }
    @Positive Price price = new Price(0);
    @NotNull Price missing = new Price(null);
    @NotNull Price absent;
    @NotNull(payload=Unwrapping.Skip.class) Price present = new Price(null);
    @NotNull(payload=Unwrapping.Skip.class) Price empty;
    @NotBlank(payload=Unwrapping.Unwrap.class) Label label = new Label(" ");
    @NotNull Label optional = new Label(null);
    List<@Positive Price> entries = Arrays.asList(new Price(-2), new Price(4));
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            List<String> rows = new ArrayList<>();
            for (var f : factory.getValidator().validate(new ValidationUnwrapProbe()))
                rows.add(f.getPropertyPath()+"="+f.getInvalidValue());
            Collections.sort(rows);
            for (String row : rows) System.out.println(row);
        }
    }
}
