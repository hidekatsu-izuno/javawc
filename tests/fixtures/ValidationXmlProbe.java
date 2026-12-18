import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.valueextraction.*;
import java.lang.reflect.*;
import java.time.*;
import java.util.*;

public class ValidationXmlProbe {
    public static class Text implements MessageInterpolator {
        public String interpolate(String template,Context context) {return "custom";}
        public String interpolate(String template,Context context,Locale locale) {return "locale";}
    }
    public static class Fixed implements ClockProvider {
        public Clock getClock() {return Clock.fixed(Instant.EPOCH, ZoneOffset.UTC);}
    }
    public static class Names implements ParameterNameProvider {
        public List<String> getParameterNames(Method m) {return Collections.nCopies(m.getParameterCount(),"xml");}
        public List<String> getParameterNames(Constructor<?> ctor) {return Collections.nCopies(ctor.getParameterCount(),"xml");}
    }
    public static class Validators implements ConstraintValidatorFactory {
        public <T extends ConstraintValidator<?,?>> T getInstance(Class<T> type) {
            try {return type.getConstructor().newInstance();}
            catch(Exception e){throw new ValidationException(e);}
        }
        public void releaseInstance(ConstraintValidator<?,?> instance) {}
    }
    static class Box<T> {}
    public static class Reader implements ValueExtractor<Box<@ExtractedValue ?>> {
        public void extractValues(Box<?> box,ValueReceiver receiver){receiver.value("xml",null);}
    }
    static class BoxForm { Box<@NotNull String> field=new Box<>(); }
    @NotNull String missing;
    @Future Instant later=Instant.ofEpochSecond(1);
    static void describe(Configuration<?> config) {
        BootstrapConfiguration b=config.getBootstrapConfiguration();
        System.out.println(b==config.getBootstrapConfiguration());
        System.out.println(b.getDefaultProviderClassName()+"/"+b.getMessageInterpolatorClassName()+"/"+b.getClockProviderClassName());
        System.out.println(b.getTraversableResolverClassName()+"/"+b.getConstraintValidatorFactoryClassName()+"/"+b.getParameterNameProviderClassName());
        System.out.println(b.getConstraintMappingResourcePaths()+" "+b.getValueExtractorClassNames());
        System.out.println(b.isExecutableValidationEnabled()+" "+new TreeSet<>(b.getDefaultValidatedExecutableTypes()));
        System.out.println(b.getProperties());
        try { b.getProperties().put("test","foo"); System.out.println(b.getProperties().containsKey("test")); }
        catch(UnsupportedOperationException ex){System.out.println("immutable");}
        try { b.getDefaultValidatedExecutableTypes().clear(); System.out.println(b.getDefaultValidatedExecutableTypes().size()); }
        catch(UnsupportedOperationException ex){System.out.println("immutable");}
    }
    static void check(ValidatorFactory f) {
        try(f){
            System.out.println((f.getMessageInterpolator() instanceof Text)+" "+(f.getClockProvider() instanceof Fixed));
            System.out.println((f.getParameterNameProvider() instanceof Names)+" "+(f.getConstraintValidatorFactory() instanceof Validators));
            if(f.getParameterNameProvider() instanceof Names){
                for(var v:f.getValidator().validate(new BoxForm())) System.out.println(v.getPropertyPath());
            }
            System.out.println(f.getValidator().validate(new ValidationXmlProbe()).size());
            for (var v:f.getValidator().validateProperty(new ValidationXmlProbe(),"missing"))
                System.out.println(v.getMessage());
        }
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        var config=Validation.byDefaultProvider().configure();
        describe(config);
        check(Validation.buildDefaultValidatorFactory());
        check(config.buildValidatorFactory());
        var explicit=Validation.byDefaultProvider().configure();
        check(explicit.clockProvider(explicit.getDefaultClockProvider()).messageInterpolator(explicit.getDefaultMessageInterpolator()).buildValidatorFactory());
        var ignored=Validation.byDefaultProvider().configure();
        System.out.println(ignored.ignoreXmlConfiguration()==ignored);
        describe(ignored);
        check(ignored.buildValidatorFactory());
    }
}
