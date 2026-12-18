import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.valueextraction.*;

public class ValidationContextProbe {
    static class Box<T> { final T value; Box(T value) { this.value = value; } }
    static class Reader implements ValueExtractor<Box<@ExtractedValue ?>> {
        final String name;
        Reader(String name) { this.name = name; }
        public void extractValues(Box<?> source, ValueReceiver receiver) {
            receiver.value(name, source.value);
        }
    }
    static class Invalid implements ValueExtractor<Box<?>> {
        public void extractValues(Box<?> source, ValueReceiver receiver) {}
    }
    static class Label { String text; }
    @UnwrapByDefault
    static class LabelReader implements ValueExtractor<@ExtractedValue(type=String.class) Label> {
        public void extractValues(Label value, ValueReceiver receiver) { receiver.value(null,value.text); }
    }
    static class LabelForm { @NotNull Label label = new Label(); }
    Box<@NotBlank String> text = new Box<>("");
    static void show(Validator v) {
        try {
            for (var error : v.validate(new ValidationContextProbe()))
                System.out.println(error.getPropertyPath());
        } catch (ValidationException e) { System.out.println(e.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            ValidatorContext context = factory.usingContext();
            Validator previous = context.getValidator();
            try { context.addValueExtractor(null); }
            catch (RuntimeException e) { System.out.println(e.getClass().getSimpleName()); }
            try { context.addValueExtractor(new Invalid()); }
            catch (ValidationException e) { System.out.println(e.getClass().getSimpleName()); }
            System.out.println(context == context.addValueExtractor(new Reader("first")));
            Validator one = context.getValidator();
            show(one);
            try { context.addValueExtractor(new Reader("second")); }
            catch (ValidationException e) { System.out.println(e.getClass().getSimpleName()); }
            show(one);
            show(context.getValidator());
            LabelForm form = new LabelForm();
            System.out.println(previous.validate(form).size());
            System.out.println(context.addValueExtractor(new LabelReader()).getValidator().validate(form).size());
            System.out.println(one.validate(form).size());
            show(previous);
            show(factory.getValidator());
            show(factory.usingContext().addValueExtractor(new Reader("other")).getValidator());
        }
    }
}
