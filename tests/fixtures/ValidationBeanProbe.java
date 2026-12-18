import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import java.util.*;

public class ValidationBeanProbe {
    interface Extra {}
    interface Full extends Default, Extra {}
    static class InvalidType {
        @NotBlank Long number;
    }
    static class Parent {
        @NotNull private String inherited;
        @NotNull static String ignored;
    }
    static class Form extends Parent {
        @Size(min=2, max=4, message="length {min}..{max}") @NotBlank String title = " ";
        @AssertTrue boolean accepted;
        @NotEmpty List<String> items = new ArrayList<>();
        @Size(max=1) int[] numbers = {1, 2};
        @NotEmpty Map<String,Integer> map = Collections.emptyMap();
        @Max(9) @Min(value=20, groups=Extra.class) long amount = 12;
        @PositiveOrZero Integer count = -1;
        @Pattern(regexp="[a-z]+", flags=Pattern.Flag.CASE_INSENSITIVE) String code="42";
        @Email String email = "a..b@example.org";
        @Email(regexp=".+@example[.]org") String limited = "abc@example.net";
        @Negative Integer nullable;
        @NegativeOrZero double ratio = 0.5;
        @Positive int score = 0;
        @Digits(integer=2, fraction=1) @DecimalMax("999.01")
        java.math.BigDecimal price = new java.math.BigDecimal("999.02");
        @DecimalMin(value="0.001", inclusive=false)
        java.math.BigDecimal floor = new java.math.BigDecimal("0.001");
        @Min(-1) java.math.BigInteger big = new java.math.BigInteger("-9223372036854775809");
        @Future java.time.Instant instant = java.time.Instant.EPOCH;
        @Past java.time.LocalDate day = java.time.LocalDate.of(2999, 12, 31);
        @FutureOrPresent Date old = new Date(0);
        @PastOrPresent java.time.Year year = java.time.Year.of(2999);
        @Null Object reserved = "bad";
        @NotNull(groups=Extra.class) @NotNull(message="required") String name;
        @Negative private int getDebt() { return -2; }
        @NotBlank public String getLabel() { return "\u2003"; }
        @AssertFalse public boolean isLocked() { return true; }
    }
    static void show(Set<ConstraintViolation<Form>> set, Form bean) {
        List<String> rows = new ArrayList<>();
        for (ConstraintViolation<Form> v : set) {
            if (v.getRootBean() != bean || v.getLeafBean() != bean || v.getRootBeanClass() != Form.class)
                throw new AssertionError("wrong violation owner");
            if (v.getExecutableParameters() != null || v.getExecutableReturnValue() != null)
                throw new AssertionError("executable metadata");
            Path path = v.getPropertyPath();
            Path.Node node = path.iterator().next();
            if (!path.toString().equals(node.getName()) || node.isInIterable() || node.getKey() != null
                    || node.getIndex() != null || node.getKind() != ElementKind.PROPERTY)
                throw new AssertionError("wrong path");
            if (node.as(Path.PropertyNode.class).getContainerClass() != null)
                throw new AssertionError("unexpected container");
            Object invalid = v.getInvalidValue();
            if (invalid instanceof Date d) invalid = d.getTime();
            if (invalid instanceof int[] a) invalid = Arrays.toString(a);
            rows.add(path + " " + invalid
                + " " + v.getMessageTemplate() + " " + v.getMessage());
        }
        Collections.sort(rows);
        System.out.println(rows.size());
        for (String row : rows) System.out.println(row);
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.ENGLISH);
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            Form f = new Form();
            Throwable cause = new IllegalArgumentException("bad");
            ValidationException failure = new UnexpectedTypeException("message", cause);
            if (failure.getCause() != cause || !"message".equals(failure.getMessage()))
                throw new AssertionError("validation exception");
            if (validator.unwrap(Validator.class) != validator || factory.unwrap(ValidatorFactory.class) != factory)
                throw new AssertionError("unwrap");
            try { validator.validate(new InvalidType()); }
            catch (UnexpectedTypeException e) { System.out.println("unsupported type"); }
            show(validator.validate(f), f);
            show(validator.validate(f, Extra.class), f);
            show(validator.validate(f, Full.class), f);
            show(validator.validateProperty(f, "title"), f);
            show(validator.validateValue(Form.class, "amount", 30L), null);
            show(validator.validateValue(Form.class, "code", "ABC"), null);
            show(validator.validateValue(Form.class, "title", null), null);
            for (String v : new String[]{"", "u+tag@host", "a@example.org", "a@-host", "a@b.", "a".repeat(65)+"@host"})
                show(validator.validateValue(Form.class, "email", v), null);
            f.title = "AB";
            show(validator.validateProperty(f, "title"), f);
            try { validator.validateProperty(f, "missing"); }
            catch (IllegalArgumentException e) { System.out.println("missing"); }
            try { validator.validate(null); }
            catch (IllegalArgumentException e) { System.out.println("null"); }
        }
    }
}
