import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.lang.annotation.*;
import java.time.*;
import java.util.*;

public class ValidationClockProbe {
    @Target(ElementType.FIELD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Check.class)
    public @interface AtEpoch {
        String message() default "epoch";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<AtEpoch, Instant> {
        public boolean isValid(Instant value, ConstraintValidatorContext ctx) {
            return ctx.getClockProvider().getClock().instant().equals(value);
        }
    }
    @FutureOrPresent @AtEpoch Instant exact = Instant.EPOCH;
    @Past Date earlier = new Date(-1L);
    @Future Date later = new Date(1L);
    @PastOrPresent LocalDate local = LocalDate.of(1970,1,1);
    @Future LocalTime opening = LocalTime.of(9,0);
    @Past Year year = Year.of(1970);
    static void show(Validator validator) {
        List<String> names = new ArrayList<>();
        for (var f : validator.validate(new ValidationClockProbe()))
            names.add(f.getPropertyPath()+" "+f.getMessageTemplate());
        Collections.sort(names);
        System.out.println(names);
    }
    public static void main(String[] args) {
        try (ValidatorFactory f = Validation.buildDefaultValidatorFactory()) {
            ValidatorContext context = f.usingContext();
            ClockProvider first = () -> Clock.fixed(Instant.EPOCH, ZoneOffset.ofHours(-3));
            System.out.println(context.clockProvider(first) == context);
            Validator a = context.getValidator();
            Validator b = context.clockProvider(() -> Clock.fixed(Instant.ofEpochMilli(42),ZoneOffset.UTC)).getValidator();
            context.clockProvider(null);
            show(a);
            show(b);
            show(a);
        }
    }
}
