import jakarta.validation.*;
import java.lang.annotation.*;

public class ValidationFactoryProbe {
    @Retention(RetentionPolicy.RUNTIME) @Target(ElementType.FIELD)
    @Constraint(validatedBy=Check.class)
    public @interface Rule {
        String message() default "fail";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Rule,String> {
        final Store creator;
        Check(Store store) { creator = store; }
        public void initialize(Rule rule) { creator.initialized++; }
        public boolean isValid(String value, ConstraintValidatorContext context) {
            return creator.name.equals(value);
        }
    }
    static class Store implements ConstraintValidatorFactory {
        final String name;
        int created, initialized, released;
        Store(String name) { this.name = name; }
        public <T extends ConstraintValidator<?,?>> T getInstance(Class<T> type) {
            if (type != Check.class) throw new AssertionError(type);
            created++;
            if (name.equals("null")) return null;
            return type.cast(new Check(this));
        }
        public void releaseInstance(ConstraintValidator<?,?> instance) {
            if (((Check)instance).creator != this) throw new AssertionError();
            released++;
        }
        void show() { System.out.println(name+" "+created+":"+initialized+":"+released); }
    }
    @Rule String a = "factory";
    @Rule String b = "context";
    static void check(Validator v) {
        for (var violation : v.validate(new ValidationFactoryProbe()))
            System.out.println(violation.getPropertyPath());
    }
    public static void main(String[] args) {
        Store factory = new Store("factory"), other = new Store("context");
        var conf = Validation.byDefaultProvider().configure();
        System.out.println(conf.constraintValidatorFactory(factory)==conf);
        ValidatorFactory f = conf.buildValidatorFactory();
        System.out.println(f.getConstraintValidatorFactory()==factory);
        check(f.getValidator());
        check(f.getValidator());
        var ctx = f.usingContext();
        Validator custom=ctx.constraintValidatorFactory(other).getValidator();
        check(custom);
        check(ctx.constraintValidatorFactory(null).getValidator());
        check(custom);
        factory.show();
        other.show();
        try (var second=conf.buildValidatorFactory()) { check(second.getValidator()); }
        factory.show();
        f.close();
        f.close();
        factory.show();
        other.show();
        try (var broken=conf.constraintValidatorFactory(new Store("null")).buildValidatorFactory()) {
            check(broken.getValidator());
        } catch (RuntimeException e) { System.out.println(e.getClass().getSimpleName()); }
    }
}
