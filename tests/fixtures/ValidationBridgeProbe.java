import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.metadata.*;
import java.lang.reflect.Method;

public class ValidationBridgeProbe {
    public interface Api<T> {
        @NotNull T read(@NotNull T key);
    }
    public static class Base implements Api<String> {
        @Size(min=3) public String read(String input) { throw new AssertionError(); }
        public Integer read(Integer unrelated) { throw new AssertionError(); }
    }
    public static class Plain implements Api<String> {
        public String read(String input) { throw new AssertionError(); }
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            var ev = validator.forExecutables();
            for (Object bean : new Object[]{new Base(), new Plain()}) {
                Class<?> type = bean.getClass();
                BeanDescriptor info = validator.getConstraintsForClass(type);
                System.out.println(type.getSimpleName()+" "+info.getConstrainedMethods(MethodType.NON_GETTER).size());
                for (Class<?> arg : new Class<?>[]{Object.class, String.class, Integer.class}) {
                    var md = info.getConstraintsForMethod("read", arg);
                    if (md == null) System.out.println("missing "+arg.getSimpleName());
                    else {
                        var p = md.getParameterDescriptors().get(0);
                        System.out.println(arg.getSimpleName()+" "+p.getName()+" "+p.getElementClass().getSimpleName()
                            +" "+p.getConstraintDescriptors().size()+" "+md.getReturnValueDescriptor().getConstraintDescriptors().size());
                    }
                }
                for (Method m : new Method[]{Api.class.getMethod("read", Object.class),
                        type.getMethod("read", Object.class), type.getMethod("read", String.class)}) {
                    System.out.println(ev.validateParameters(bean, m, new Object[]{null}).size()
                        +" "+ev.validateReturnValue(bean, m, null).size()
                        +" "+ev.validateReturnValue(bean, m, "x").size());
                }
            }
        }
    }
}
