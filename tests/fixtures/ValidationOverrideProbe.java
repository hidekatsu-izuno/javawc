import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.metadata.*;
import java.lang.reflect.Method;

public class ValidationOverrideProbe {
    public interface Api {
        @NotNull String read(@NotBlank String key);
    }
    public static class Base implements Api {
        @Size(min=3) public String read(String input) { throw new AssertionError(); }
        @NotNull public String read(int index) { throw new AssertionError(); }
    }
    public static class Derived extends Base {
        @Pattern(regexp="ok.*") public String read(String name) { throw new AssertionError(); }
    }
    public static class Other implements Api {
        public String read(String input) { throw new AssertionError(); }
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            var ev = validator.forExecutables();
            for (Api bean : new Api[]{new Base(), new Derived(), new Other()}) {
                Class<?> type = bean.getClass();
                BeanDescriptor info = validator.getConstraintsForClass(type);
                MethodDescriptor method = info.getConstraintsForMethod("read", String.class);
                System.out.println(info.getConstrainedMethods(MethodType.NON_GETTER).size()
                    + "/" + method.getReturnValueDescriptor().getConstraintDescriptors().size()
                    + "/" + method.getParameterDescriptors().get(0).getName());
                for (Class<?> owner : new Class<?>[]{Api.class, type}) {
                    Method m = owner.getMethod("read", String.class);
                    for (var violation : ev.validateParameters(bean, m, new Object[]{""}))
                        System.out.println(violation.getPropertyPath());
                    for (String result : new String[]{null, "", "abc", "okay"})
                        System.out.println(ev.validateReturnValue(bean, m, result).size());
                }
            }
        }
    }
}
