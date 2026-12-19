import jakarta.validation.*;
import jakarta.validation.spi.BootstrapState;
import jakarta.validation.spi.ConfigurationState;
import jakarta.validation.spi.ValidationProvider;
import jakarta.validation.valueextraction.ValueExtractor;
import java.io.InputStream;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

// The reference classpath contains only the Validation API and this application.
public class ValidationSpiProbe {
    static final class Config implements Configuration<Config>, ConfigurationState {
        final Provider owner;
        final Map<String,String> properties = new HashMap<>();
        boolean ignoreXml;

        Config(Provider owner) { this.owner = owner; }

        public Config ignoreXmlConfiguration() { ignoreXml = true; return this; }
        public Config addProperty(String key, String value) { properties.put(key, value); return this; }
        public ValidatorFactory buildValidatorFactory() { return owner.buildValidatorFactory(this); }
        public boolean isIgnoreXmlConfiguration() { return ignoreXml; }
        public Map<String,String> getProperties() { return properties; }
        public Set<InputStream> getMappingStreams() { return Set.of(); }
        public Set<ValueExtractor<?>> getValueExtractors() { return Set.of(); }
        public MessageInterpolator getMessageInterpolator() { return null; }
        public TraversableResolver getTraversableResolver() { return null; }
        public ConstraintValidatorFactory getConstraintValidatorFactory() { return null; }
        public ParameterNameProvider getParameterNameProvider() { return null; }
        public ClockProvider getClockProvider() { return null; }
        public MessageInterpolator getDefaultMessageInterpolator() { return null; }
        public TraversableResolver getDefaultTraversableResolver() { return null; }
        public ConstraintValidatorFactory getDefaultConstraintValidatorFactory() { return null; }
        public ParameterNameProvider getDefaultParameterNameProvider() { return null; }
        public ClockProvider getDefaultClockProvider() { return null; }
        public BootstrapConfiguration getBootstrapConfiguration() { return null; }
        public Config messageInterpolator(MessageInterpolator value) { throw new UnsupportedOperationException(); }
        public Config traversableResolver(TraversableResolver value) { throw new UnsupportedOperationException(); }
        public Config constraintValidatorFactory(ConstraintValidatorFactory value) { throw new UnsupportedOperationException(); }
        public Config parameterNameProvider(ParameterNameProvider value) { throw new UnsupportedOperationException(); }
        public Config clockProvider(ClockProvider value) { throw new UnsupportedOperationException(); }
        public Config addValueExtractor(ValueExtractor<?> value) { throw new UnsupportedOperationException(); }
        public Config addMapping(InputStream value) { throw new UnsupportedOperationException(); }
    }

    public static class Provider implements ValidationProvider<Config> {
        final String name;
        final ValidationProviderResolver expected;

        public Provider() { this("service", null); }

        Provider(String name, ValidationProviderResolver expected) {
            this.name = name;
            this.expected = expected;
        }

        Config create(String kind, BootstrapState state) {
            ValidationProviderResolver fallback = state.getDefaultValidationProviderResolver();
            System.out.println(kind + "/" + name + "/" + (state.getValidationProviderResolver() == expected)
                    + "/" + (fallback != null && fallback != expected));
            return new Config(this);
        }

        public Config createSpecializedConfiguration(BootstrapState state) {
            return create("specialized", state);
        }

        public Configuration<?> createGenericConfiguration(BootstrapState state) {
            return create("generic", state);
        }

        public ValidatorFactory buildValidatorFactory(ConfigurationState state) {
            System.out.println("build/" + name + "/" + state.isIgnoreXmlConfiguration()
                    + "/" + state.getProperties().get("key") + "/" + state.getMappingStreams().size()
                    + "/" + state.getValueExtractors().size());
            return null;
        }
    }

    public static final class Selected extends Provider {
        Selected(ValidationProviderResolver resolver) { super("second", resolver); }
    }

    static final class Resolver implements ValidationProviderResolver {
        final Provider first = new Provider("first", this);
        final Selected second = new Selected(this);
        boolean empty;

        public List<ValidationProvider<?>> getValidationProviders() {
            return empty ? List.of() : List.of(first, second);
        }
    }

    public static void main(String[] args) {
        if (args.length != 0) {
            Validation.buildDefaultValidatorFactory();
            Validation.byProvider(Provider.class).configure().addProperty("key", "direct").buildValidatorFactory();
            return;
        }
        Resolver resolver = new Resolver();
        var generic = Validation.byDefaultProvider();
        System.out.println(generic.providerResolver(resolver) == generic);
        Configuration<?> first = generic.configure();
        System.out.println(((Config) first).owner == resolver.first);
        first.addProperty("key", "generic").buildValidatorFactory();

        var specific = Validation.byProvider(Selected.class);
        System.out.println(specific.providerResolver(resolver) == specific);
        Config second = specific.configure();
        System.out.println(second.owner == resolver.second);
        second.ignoreXmlConfiguration().addProperty("key", "specific").buildValidatorFactory();

        resolver.empty = true;
        try {
            generic.configure();
            System.out.println("unexpected generic success");
        } catch (ValidationException e) {
            System.out.println("empty generic/" + e.getClass().getSimpleName());
        }
        try {
            specific.configure();
            System.out.println("unexpected specific success");
        } catch (ValidationException e) {
            System.out.println("empty specific/" + e.getClass().getSimpleName());
        }
    }
}
