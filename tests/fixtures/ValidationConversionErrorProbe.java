import jakarta.validation.*;
import jakarta.validation.groups.*;

public class ValidationConversionErrorProbe {
    interface A {}
    interface B {}
    @GroupSequence({A.class, B.class}) interface Ordered {}
    static class Child {}
    static class SequenceSource {
        @Valid @ConvertGroup(from=Ordered.class, to=A.class) Child child;
    }
    static class Duplicate {
        @Valid @ConvertGroup(to=A.class) @ConvertGroup(to=B.class) Child child;
    }
    static class MissingValid {
        @ConvertGroup(to=A.class) Child child;
    }
    static class InvalidGetter {
        @Valid @ConvertGroup(from=Ordered.class, to=A.class)
        public Child getChild() { throw new AssertionError(); }
    }
    static class InvalidParameter {
        public void update(@Valid @ConvertGroup(from=Ordered.class, to=A.class) Child child) {
            throw new AssertionError();
        }
    }
    static class InvalidElement {
        java.util.List<@Valid @ConvertGroup(from=Ordered.class, to=A.class) Child> children;
    }
    static void check(Validator validator, Object bean) {
        System.out.println(bean.getClass().getSimpleName());
        try {
            validator.getConstraintsForClass(bean.getClass());
            System.out.println("metadata accepted");
        } catch (ValidationException ex) { System.out.println(ex.getClass().getSimpleName()); }
        try {
            validator.validate(bean);
            System.out.println("validation accepted");
        } catch (ValidationException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        try (var factory = Validation.buildDefaultValidatorFactory()) {
            var validator = factory.getValidator();
            check(validator, new SequenceSource());
            check(validator, new Duplicate());
            check(validator, new MissingValid());
            check(validator, new InvalidGetter());
            check(validator, new InvalidParameter());
            check(validator, new InvalidElement());
        }
    }
}
