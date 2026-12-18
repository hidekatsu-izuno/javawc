import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;
import jakarta.validation.valueextraction.Unwrapping;

public class ValidationContainerProbe {
    interface Extra {}
    static class Item {
        @NotBlank String text = " ";
    }
    static class SpecialItem extends Item {}
    static class Form {
        List<@NotBlank String> names = Arrays.asList("ok", "", null);
        Collection<@Positive Integer> scores = Arrays.asList(2, -1);
        Set<@NotNull String> tags = Collections.singleton(null);
        Map<@NotBlank String, @NotNull String> labels = new LinkedHashMap<>();
        Optional<@NotNull String> title = Optional.empty();
        List<@Valid Item> items = Arrays.asList(null, new Item());
        @Valid Item[] array = {null,new Item()};
        @Valid Item[] covariant = new SpecialItem[]{new SpecialItem()};
        Optional<@Valid Item> single = Optional.of(new Item());
        @Min(5) OptionalInt count = OptionalInt.of(3);
        @NotNull OptionalLong missing = OptionalLong.empty();
        @NotNull(payload=Unwrapping.Skip.class) OptionalInt skipped = OptionalInt.empty();
        @NotNull(payload=Unwrapping.Unwrap.class) Optional<String> forced = Optional.empty();
        @Positive OptionalDouble discount = OptionalDouble.of(-0.25);
        @Valid Map<String,Item> indexed = Collections.singletonMap("home",new Item());
        List<List<@NotNull String>> nested = Collections.singletonList(Arrays.asList("ok", null));
        Map<String,List<@NotBlank String>> grouped = Collections.singletonMap("k",Collections.singletonList(""));
        List<@NotBlank(groups=Extra.class) String> getExtra() { return Arrays.asList(""); }
        Form() { labels.put("", null); labels.put("key", null); }
    }
    static void show(Set<ConstraintViolation<Form>> failures) {
        List<String> rows = new ArrayList<>();
        for (ConstraintViolation<Form> v : failures) {
            String s = v.getPropertyPath() + " " + v.getInvalidValue() + " " + v.getMessage();
            for (Path.Node n : v.getPropertyPath()) {
                Class<?> type;
                Integer arg;
                if (n.getKind() == ElementKind.PROPERTY) {
                    Path.PropertyNode p = n.as(Path.PropertyNode.class);
                    type=p.getContainerClass(); arg=p.getTypeArgumentIndex();
                } else {
                    Path.ContainerElementNode p = n.as(Path.ContainerElementNode.class);
                    type=p.getContainerClass(); arg=p.getTypeArgumentIndex();
                }
                s += " | " + n.getKind() + ":" + n.getName() + ":" + n + ":" + n.isInIterable()
                    + ":" + n.getIndex() + ":" + n.getKey() + ":" + type + ":" + arg;
            }
            rows.add(s);
        }
        Collections.sort(rows);
        for (String s : rows) System.out.println(s);
        System.out.println(rows.size());
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.ENGLISH);
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            Form form = new Form();
            show(validator.validate(form));
            show(validator.validate(form, Extra.class));
            show(validator.validateProperty(form,"names"));
            show(validator.validateValue(Form.class,"names", Arrays.asList("", "ok")));
            show(validator.validateValue(Form.class,"names",null));
        }
    }
}
