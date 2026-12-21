import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.spi.*;
import jakarta.validation.valueextraction.*;
import java.util.*;

public class ValidationExtractorStateProbe {
    static class Pair<A,B> {}
    static class Ambiguous { @Valid Pair<String,String> pair = new Pair<>(); }
    static class Form {
        Pair<@NotNull String,@NotNull String> pair = new Pair<>();
    }
    public static abstract class First implements ValueExtractor<Pair<@ExtractedValue ?,?>> {
        public void extractValues(Pair<?,?> value, ValueReceiver receiver) {
            receiver.value(getClass().getSimpleName(), null);
        }
    }
    public static class Service extends First {}
    public static class Xml extends First {}
    public static class Program extends First {}
    public static class Other implements ValueExtractor<Pair<?,@ExtractedValue ?>> {
        public void extractValues(Pair<?,?> value, ValueReceiver receiver) {
            receiver.indexedValue("Other", 7, null);
        }
    }
    interface Config extends Configuration<Config> {}
    static Set<ValueExtractor<?>> captured;
    static String names(Set<ValueExtractor<?>> entries) {
        var result = new ArrayList<String>();
        for (var entry : entries) result.add(entry.getClass().getSimpleName());
        Collections.sort(result);
        return result.toString();
    }
    public static class Forward implements ValidationProvider<Config> {
        ValidationProvider<?> delegate;
        public Config createSpecializedConfiguration(BootstrapState state) {
            throw new AssertionError();
        }
        public Configuration<?> createGenericConfiguration(BootstrapState state) {
            delegate = state.getDefaultValidationProviderResolver().getValidationProviders().get(0);
            return delegate.createGenericConfiguration(state);
        }
        public ValidatorFactory buildValidatorFactory(ConfigurationState state) {
            captured = state.getValueExtractors();
            System.out.println("active " + names(captured) + " " + captured.equals(state.getValueExtractors()));
            return delegate.buildValidatorFactory(state);
        }
    }
    static void check(boolean ignore, boolean override) {
        Forward provider = new Forward();
        Configuration<?> config = Validation.byDefaultProvider().providerResolver(() -> List.of(provider)).configure();
        ConfigurationState state = (ConfigurationState) config;
        if (ignore) config.ignoreXmlConfiguration();
        if (override) config.addValueExtractor(new Program());
        var before = state.getValueExtractors();
        try (var factory = config.buildValidatorFactory()) {
            System.out.println("before " + names(before) + " after " + names(state.getValueExtractors()));
            var rows = new ArrayList<String>();
            for (var violation : factory.getValidator().validate(new Form()))
                rows.add(violation.getPropertyPath().toString());
            Collections.sort(rows);
            System.out.println(rows);
            try {
                factory.getValidator().validate(new Ambiguous());
                throw new AssertionError("ambiguous extractors");
            } catch (ConstraintDeclarationException expected) {
                System.out.println("ambiguous");
            }
        }
    }
    static void reuse() {
        var provider = new Forward();
        var config = Validation.byDefaultProvider().providerResolver(() -> List.of(provider)).configure();
        var state = (ConfigurationState) config;
        try (var first = config.buildValidatorFactory()) {
            var snapshot = state.getValueExtractors();
            var program = new Program();
            config.addValueExtractor(program);
            System.out.println("pending " + names(state.getValueExtractors()));
            try (var second = config.buildValidatorFactory()) {
                System.out.println("retained " + names(snapshot) + " active " + names(captured));
                System.out.println("identity " + captured.contains(program));
                for (var factory : List.of(first, second)) {
                    for (var violation : factory.getValidator().validate(new Form())) {
                        String path = violation.getPropertyPath().toString();
                        if (path.contains("<A>")) System.out.println(path);
                    }
                }
            }
        }
    }
    public static void main(String[] args) {
        check(false, false);
        check(true, false);
        check(false, true);
        check(true, true);
        reuse();
    }
}
