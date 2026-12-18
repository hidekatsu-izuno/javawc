import jakarta.validation.*;
import java.lang.annotation.*;

public class ValidationPropertyProbe {
    @Target(ElementType.TYPE) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface Flag {
        String message() default "${validatedValue.name}/${validatedValue.ready}/${validatedValue.count}/${validatedValue.URL}/[${validatedValue.extra}]/${validatedValue.child.name}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Flag, Entry> {
        public boolean isValid(Entry value, ConstraintValidatorContext ctx) { return false; }
    }
    public static class Base {
        public String getName() { return "base"; }
        public String getURL() { return "url"; }
    }
    @Flag
    public static class Entry extends Base {
        int calls;
        public boolean isReady() { return true; }
        public int getCount() { return ++calls; }
        public String getExtra() { return null; }
        public Base getChild() { return calls == 1 ? new Base() : null; }
    }
    public static class Derived extends Entry {
        public String getName() { return "derived"; }
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator validator = factory.getValidator();
            for (Entry entry : new Entry[]{new Entry(), new Derived()}) {
                for (int i=0; i<2; i++)
                    for (var violation : validator.validate(entry))
                        System.out.println(violation.getMessage()+" "+entry.calls);
            }
        }
    }
}
