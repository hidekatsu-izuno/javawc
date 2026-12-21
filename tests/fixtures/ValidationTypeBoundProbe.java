import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationTypeBoundProbe {
    public static class Root<T extends CharSequence, V extends T> {
        public Root() {}
        public <N extends Number> Root(List<@Positive N> ids) { throw new AssertionError(); }
        List<@NotBlank T> text;
        Map<String, List<@Size(min=2) V>> nested;
        public List<@NotBlank T> getNames() { return text; }
        public <T extends Number> List<@Positive T> count(List<@Positive T> input) {
            throw new AssertionError();
        }
    }
    public static class Child extends Root<String, String> {
        Child() {
            text = List.of("", "valid");
            nested = Map.of("key", List.of("a", "abc"));
        }
    }
    public static class Unbounded<T> {
        List<@NotBlank T> values;
    }
    public static class Plain extends Unbounded<String> {
        Plain() { values = List.of(""); }
    }
    public static class Paths {
        List<List<List<@NotBlank String>>> triple;
        List<List<@Valid String>> cascade;
        List<@NotNull List<@NotBlank String>> both;
        List<List<@NotBlank String>> merged;
        public List<@NotNull List<String>> getMerged() { return merged; }
    }
    static void elements(jakarta.validation.metadata.ContainerDescriptor parent) {
        for (var child : parent.getConstrainedContainerElementTypes()) {
            System.out.println(child.getElementClass());
            elements(child);
        }
    }
    static void show(Set<? extends ConstraintViolation<?>> failures) {
        var names = new ArrayList<String>();
        for (var violation : failures) names.add(violation.getPropertyPath().toString());
        Collections.sort(names);
        System.out.println(names);
    }
    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            var bean = new Child();
            var paths = validator.getConstraintsForClass(Paths.class);
            for (String name : new String[]{"triple", "cascade", "both", "merged"})
                elements(paths.getConstraintsForProperty(name));
            var info = validator.getConstraintsForClass(Child.class);
            elements(info.getConstraintsForProperty("text"));
            elements(info.getConstraintsForProperty("nested"));
            var descriptor = info.getConstraintsForMethod("count", List.class);
            elements(descriptor.getParameterDescriptors().get(0));
            elements(descriptor.getReturnValueDescriptor());
            try { show(validator.validate(bean)); }
            catch (UnexpectedTypeException ex) { System.out.println("unexpected bean"); }
            try { show(validator.validate(new Plain())); }
            catch (UnexpectedTypeException ex) { System.out.println("unexpected plain"); }
            var method = Root.class.getMethod("count", List.class);
            var exec = validator.forExecutables();
            var constructor = Root.class.getConstructor(List.class);
            show(exec.validateConstructorParameters(constructor, new Object[] { List.of(0, 1) }));
            try { show(exec.validateParameters(bean, method, new Object[] {List.of(-2, 3)})); }
            catch (UnexpectedTypeException ex) { System.out.println("unexpected parameter"); }
            try { show(exec.validateReturnValue(bean, method, List.of(1, -1))); }
            catch (UnexpectedTypeException ex) { System.out.println("unexpected return"); }
        }
    }
}
