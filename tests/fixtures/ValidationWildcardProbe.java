import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.metadata.*;
import java.util.*;

public class ValidationWildcardProbe {
    public static class Row<T extends CharSequence> {
        List<@NotNull ?> any = Arrays.asList(null, "ok");
        List<@NotNull ? super String> lower = Arrays.asList(null, 1);
        List<@NotNull ? extends Number> upper = Arrays.asList(null, 1);
        List<@NotNull ? extends T> variable = Collections.singletonList(null);
        List<? extends @NotNull String> bound = Collections.singletonList(null);
        List<? super @NotNull String> lowerBound = Collections.singletonList(null);
        Map<String, List<@NotNull ?>> nested = Map.of("key", Collections.singletonList(null));
        List<? extends List<@NotNull String>> inside = List.of(Collections.singletonList(null));
        public List<@NotNull ?> copy(List<@NotNull ? super String> values) {
            throw new AssertionError();
        }
    }
    public static class Bad {
        List<@NotBlank ? super String> lower = List.of("ok");
        List<@NotBlank ?> any = List.of("ok");
    }
    static void info(String name, ContainerDescriptor descriptor) {
        if (descriptor == null) {
            System.out.println(name + " absent");
            return;
        }
        for (ContainerElementTypeDescriptor element : descriptor.getConstrainedContainerElementTypes()) {
            System.out.println(name + " " + element.getElementClass() + " " + element.hasConstraints());
            info(name + "[]", element);
        }
    }
    static void show(Set<? extends ConstraintViolation<?>> violations) {
        List<String> paths = new ArrayList<>();
        for (ConstraintViolation<?> v : violations) paths.add(v.getPropertyPath().toString());
        Collections.sort(paths);
        System.out.println(paths);
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            Row<String> row = new Row<>();
            BeanDescriptor bean = validator.getConstraintsForClass(Row.class);
            for (String key : new String[]{"any","lower","upper","variable","bound","lowerBound","nested","inside"})
                info(key, bean.getConstraintsForProperty(key));
            show(validator.validate(row));
            MethodDescriptor copy = bean.getConstraintsForMethod("copy", List.class);
            info("parameter", copy.getParameterDescriptors().get(0));
            info("return", copy.getReturnValueDescriptor());
            var method = Row.class.getMethod("copy", List.class);
            var exec = validator.forExecutables();
            show(exec.validateParameters(row, method, new Object[]{row.lower}));
            show(exec.validateReturnValue(row, method, row.any));
            for (String key : new String[]{"any","lower"}) {
                try { show(validator.validateProperty(new Bad(), key)); }
                catch (UnexpectedTypeException expected) { System.out.println(key + " unexpected type"); }
            }
        }
    }
}
