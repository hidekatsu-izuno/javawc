import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.valueextraction.*;
import java.time.*;

public class ValidationConfigurationProbe {
    static class Box<T> { final T value; Box(T value) { this.value = value; } }
    static class Reader implements ValueExtractor<Box<@ExtractedValue ?>> {
        final String name;
        Reader(String name) { this.name=name; }
        public void extractValues(Box<?> source, ValueReceiver receiver) {
            receiver.value(name, source.value);
        }
    }
    public static class DefaultReader extends Reader {
        public DefaultReader() { super("service"); }
    }
    static class Form { Box<@NotNull String> field = new Box<>(null); }
    static class Time { @Future Instant instant = Instant.ofEpochSecond(1); }
    static void check(Validator v) {
        System.out.print(v.validate(new Time()).size()+" ");
        try {
            for (var violation : v.validate(new Form())) System.out.println(violation.getPropertyPath());
        } catch (ValidationException e) { System.out.println(e.getClass().getSimpleName()); }
    }
    public static void main(String[] args) {
        Configuration<?> config=Validation.byDefaultProvider().configure();
        var bootstrap=config.getBootstrapConfiguration();
        System.out.println(bootstrap==config.getBootstrapConfiguration());
        System.out.println(bootstrap.getMessageInterpolatorClassName()+" "+bootstrap.getClockProviderClassName());
        System.out.println(bootstrap.getProperties().size()+" "+bootstrap.getConstraintMappingResourcePaths().size());
        System.out.println(bootstrap.isExecutableValidationEnabled()+" "+new java.util.TreeSet<>(bootstrap.getDefaultValidatedExecutableTypes()));
        System.out.println(config.getDefaultClockProvider()!=null);
        System.out.println(config.getDefaultParameterNameProvider()!=null);
        System.out.println(config.getDefaultConstraintValidatorFactory()!=null);
        ClockProvider early=()->Clock.fixed(Instant.EPOCH, ZoneOffset.UTC);
        ClockProvider late=()->Clock.fixed(Instant.ofEpochSecond(2), ZoneOffset.UTC);
        System.out.println(config.clockProvider(early)==config);
        try (ValidatorFactory first=config.buildValidatorFactory()) {
            System.out.println(config.addValueExtractor(new Reader("factory"))==config);
            try (ValidatorFactory second=config.clockProvider(late).buildValidatorFactory()) {
                System.out.println(first.getClockProvider()==early);
                System.out.println(second.getClockProvider()==late);
                check(first.getValidator());
                check(second.getValidator());
                ValidatorContext ctx=second.usingContext();
                check(ctx.getValidator());
                check(ctx.addValueExtractor(new Reader("context")).clockProvider(early).getValidator());
                check(ctx.clockProvider(null).getValidator());
                check(second.getValidator());
            }
        }
        try {config.addValueExtractor(new Reader("duplicate"));}
        catch(RuntimeException ex){System.out.println(ex.getClass().getSimpleName());}
        try {config.addValueExtractor(null);}
        catch(RuntimeException ex){System.out.println(ex.getClass().getSimpleName());}
        try (ValidatorFactory third=config.buildValidatorFactory()) {check(third.getValidator());}
    }
}
