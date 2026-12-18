import jakarta.validation.*;
import java.lang.reflect.*;
import java.util.*;

public class ValidationProviderProbe {
    public ValidationProviderProbe(String name, int count) {}
    public void update(long timestamp, String... values) {}
    public static class Valid implements ConstraintValidator<jakarta.validation.constraints.NotBlank,String> {
        public boolean isValid(String value,ConstraintValidatorContext ctx){return true;}
    }
    public static class Missing extends Valid {
        public Missing(int x) {}
    }
    public static class Broken extends Valid {
        public Broken() {throw new IllegalStateException("bad");}
    }
    static void check(List<String> names) {
        System.out.print(names);
        try { names.add("x"); System.out.println(" mutable"); }
        catch (UnsupportedOperationException e) {System.out.println(" immutable");}
    }
    public static void main(String[] args) throws Exception {
        try (ValidatorFactory f=Validation.buildDefaultValidatorFactory()) {
            ParameterNameProvider names=f.getParameterNameProvider();
            Class<?> type=ValidationProviderProbe.class;
            check(names.getParameterNames(type.getConstructor(String.class,int.class)));
            check(names.getParameterNames(type.getMethod("update",long.class,String[].class)));
            check(names.getParameterNames(Valid.class.getConstructor()));
            ConstraintValidatorFactory validators=f.getConstraintValidatorFactory();
            Valid v=validators.getInstance(Valid.class);
            System.out.println(v.getClass()==Valid.class && v!=validators.getInstance(Valid.class));
            validators.releaseInstance(v);
            for(Class<? extends Valid> invalid:Arrays.asList(Missing.class,Broken.class)) {
                try { validators.getInstance(invalid); }
                catch(ValidationException e) {System.out.println(e.getCause().getClass().getName());}
            }
        }
    }
}
