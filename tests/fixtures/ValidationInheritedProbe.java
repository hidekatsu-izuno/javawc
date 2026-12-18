import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.metadata.*;
import java.lang.reflect.Method;

public class ValidationInheritedProbe {
    public static class Root<T> {
        @NotNull public T echo(@NotNull T value) { throw new AssertionError(); }
    }
    public static class Mid<K,V> extends Root<V> {}
    public static class Text extends Mid<Integer,String> {}
    public static class Count extends Root<Integer> {}
    public static class Bounded<T extends CharSequence> {
        @NotBlank public T echo(@NotBlank T value) { throw new AssertionError(); }
    }
    public static class Name extends Bounded<String> {}
    static void show(Validator validator, Object bean) throws Exception {
        BeanDescriptor info = validator.getConstraintsForClass(bean.getClass());
        var methods = info.getConstrainedMethods(MethodType.NON_GETTER);
        System.out.println(bean.getClass().getSimpleName()+" "+methods.size());
        for (Class<?> key : new Class<?>[]{Object.class,CharSequence.class,String.class,Integer.class}) {
            var method = info.getConstraintsForMethod("echo",key);
            if(method == null) continue;
            System.out.println(key.getSimpleName()+" "+method.getParameterDescriptors().get(0).getElementClass().getSimpleName()
                +" "+method.getReturnValueDescriptor().getElementClass().getSimpleName());
        }
        Method m = bean instanceof Bounded<?> ? Bounded.class.getMethod("echo",CharSequence.class) : Root.class.getMethod("echo",Object.class);
        var ev = validator.forExecutables();
        for (Object arg : new Object[]{null, "hello", Integer.valueOf(1)}) {
            try {
                var failures = ev.validateParameters(bean,m,new Object[]{arg});
                System.out.println(failures.size());
                for (var f : failures)
                    for (var node : f.getPropertyPath())
                        if(node.getKind()==ElementKind.METHOD)
                            System.out.println(node.as(Path.MethodNode.class).getParameterTypes().get(0).getSimpleName());
            } catch (IllegalArgumentException e) { System.out.println("invalid"); }
        }
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v = factory.getValidator();
            show(v,new Root<String>());
            show(v,new Text());
            show(v,new Count());
            show(v,new Name());
        }
    }
}
