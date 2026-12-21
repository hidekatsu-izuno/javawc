package example;

import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationMappingExtendProbe {
    public static class Exact implements ConstraintValidator<Size,String> {
        int min;
        public void initialize(Size rule) { min = rule.min(); }
        public boolean isValid(String s, ConstraintValidatorContext c) { return s.length() == min; }
    }
    public static class General implements ConstraintValidator<Size,Object> {
        public boolean isValid(Object o, ConstraintValidatorContext c) { return false; }
    }
    public static class Text implements ConstraintValidator<NotNull,CharSequence> {
        public boolean isValid(CharSequence text, ConstraintValidatorContext c) { return text != null && text.length() > 0; }
    }
    public static class Duplicate implements ConstraintValidator<NotBlank,CharSequence> {
        public boolean isValid(CharSequence text, ConstraintValidatorContext c) { return true; }
    }
    public static class Clash { @NotBlank String value = ""; }
    public static class Extension { @Size Object value = 3; }
    public static class Row {
        @Size(min=2) String exact = "abc";
        @Size(min=2) CharSequence text = "abc";
        @Size(min=2) List<String> items = List.of("a","b");
        @Size(min=1) String[] names = {"ok"};
        @Size(min=1) int[] numbers = {1};
        @Size(min=2) Map<String,String> map = Map.of("a","b");
        @NotNull String blank = "";
        @NotNull Object missing;
        @NotNull Object erased = "";
        public @Size(min=2) String copy(@Size(min=2) String arg) { return arg; }
    }
    static void show(Set<? extends ConstraintViolation<?>> errors) {
        var names = new ArrayList<String>();
        for (var e : errors) names.add(e.getPropertyPath().toString());
        Collections.sort(names);
        System.out.println(names);
    }
    static void check(Validator v) throws Exception {
        var row = new Row();
        show(v.validate(row));
        show(v.validateProperty(row, "exact"));
        show(v.validateValue(Row.class, "items", List.of()));
        var copy = Row.class.getMethod("copy", String.class);
        show(v.forExecutables().validateParameters(row,copy,new Object[]{"abc"}));
        show(v.forExecutables().validateReturnValue(row,copy,"abc"));
        var descriptor = v.getConstraintsForClass(Row.class).getConstraintsForProperty("exact")
            .getConstraintDescriptors().iterator().next();
        System.out.println(descriptor.getConstraintValidatorClasses().contains(Exact.class));
        for (Object bean : List.of(new Extension(), new Clash())) {
            try { show(v.validate(bean)); }
            catch (UnexpectedTypeException e) { System.out.println("unexpected"); }
        }
    }
    public static void main(String[] args) throws Exception {
        try (var f = Validation.buildDefaultValidatorFactory();
             var g = Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
            check(f.usingContext().getValidator());
        }
    }
}
