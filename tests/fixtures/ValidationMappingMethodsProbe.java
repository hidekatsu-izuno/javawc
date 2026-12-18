package example;
import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationMappingMethodsProbe {
    @Target(ElementType.METHOD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy = Check.class)
    public @interface Different {
        String message() default "different";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class Check implements ConstraintValidator<Different,Object[]> {
        public boolean isValid(Object[] args,ConstraintValidatorContext ctx) {
            return !Objects.equals(args[0],args[1]);
        }
    }
    public static class Service {
        public Service(int amount) {}
        public String run(@NotNull String a, @NotNull String b) {throw new AssertionError();}
        public String run(int i) {throw new AssertionError();}
    }
    static void report(Set<? extends ConstraintViolation<?>> violations) {
        var rows = new ArrayList<String>();
        for (var item : violations) {
            rows.add(item.getPropertyPath()+" "+item.getConstraintDescriptor().getAnnotation().annotationType().getSimpleName());
        }
        Collections.sort(rows);
        System.out.println(rows);
    }
    static void check(Validator validator) throws Exception {
        var v = validator.forExecutables();
        var info = validator.getConstraintsForClass(Service.class);
        var d = info.getConstraintsForMethod("run",String.class,String.class);
        System.out.println(d.hasConstrainedParameters()+" "+d.hasConstrainedReturnValue()
            +" "+(info.getConstraintsForMethod("run",int.class)==null)
            +" "+(info.getConstraintsForConstructor(int.class)!=null));
        var service = new Service(1);
        var m = Service.class.getMethod("run",String.class,String.class);
        report(v.validateConstructorParameters(Service.class.getConstructor(int.class),new Object[]{0}));
        report(v.validateParameters(service,m,new Object[]{"x","x"}));
        report(v.validateParameters(service,m,new Object[]{null,null}));
        report(v.validateReturnValue(service,m,""));
    }
    public static void main(String[] args) throws Exception {
        try (var f=Validation.buildDefaultValidatorFactory();
             var g=Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
        }
    }
}
