import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.util.*;

public class ValidationEnclosingProbe<T extends CharSequence> {
    public class Middle<U extends T> {
        public class Inner<T extends Number> {
            List<@NotBlank U> inherited;
            List<@Positive T> shadow;
            Inner(U text, T value) {
                inherited = List.of(text);
                shadow = List.of(value);
            }
            public List<@NotBlank U> getLabels() { return inherited; }
            public <V extends U> List<@NotBlank V> echo(List<@NotBlank V> input) {
                throw new AssertionError();
            }
        }
    }

    public static <N extends Number> Object local(N number) {
        class Local {
            List<@Positive N> numbers = List.of(number);
        }
        return new Local();
    }

    static void show(Validator validator, Object bean, String... names) {
        var info = validator.getConstraintsForClass(bean.getClass());
        for (String name : names) {
            var type = info.getConstraintsForProperty(name)
                    .getConstrainedContainerElementTypes().iterator().next();
            System.out.println(name + " " + type.getElementClass());
        }
        try {
            var paths = new ArrayList<String>();
            for (var violation : validator.validate(bean))
                paths.add(violation.getPropertyPath().toString());
            Collections.sort(paths);
            System.out.println(paths);
        } catch (UnexpectedTypeException ex) {
            System.out.println("unexpected type");
        }
    }

    public static void main(String[] args) throws Exception {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            var middle = new ValidationEnclosingProbe<String>().new Middle<String>();
            var bean = middle.new Inner<Integer>("", -1);
            show(validator, bean, "inherited", "shadow", "labels");
            var method = bean.getClass().getMethod("echo", List.class);
            var executable = validator.forExecutables();
            System.out.println(executable.validateParameters(bean, method, new Object[]{List.of("")}).size());
            System.out.println(executable.validateReturnValue(bean, method, List.of("ok", "")).size());
            show(validator, local(-1), "numbers");
        }
    }
}
