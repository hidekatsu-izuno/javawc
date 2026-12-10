import java.lang.reflect.Modifier;
import java.net.URI;
import java.security.DomainLoadStoreParameter;
import java.security.KeyStore;
import java.util.HashMap;
import java.util.Map;

public class DomainLoadStoreParameterProbe {
    private static class Protection implements KeyStore.ProtectionParameter {}

    public static void main(String[] args) throws Exception {
        URI uri = URI.create("file:///guest/domain.conf#Primary");
        Protection protection = new Protection();
        Map<String, KeyStore.ProtectionParameter> source = new HashMap<>();
        source.put("first", protection);
        source.put(null, null);
        DomainLoadStoreParameter parameter = new DomainLoadStoreParameter(uri, source);
        KeyStore.LoadStoreParameter interfaceView = parameter;
        Map<String, KeyStore.ProtectionParameter> protectedValues = parameter.getProtectionParams();
        source.clear();
        source.put("late", protection);
        System.out.println("uri=" + (parameter.getConfiguration() == uri) + "|" + parameter.getConfiguration().getFragment());
        System.out.println("map=" + protectedValues.size() + "|" + (protectedValues.get("first") == protection)
                + "|" + protectedValues.containsKey(null) + "|" + protectedValues.containsKey("late")
                + "|" + (protectedValues == parameter.getProtectionParams()));
        System.out.println("interface=" + (interfaceView.getProtectionParameter() == null));
        report("clear", protectedValues::clear);
        report("put", () -> protectedValues.put("first", protection));
        report("entry", () -> protectedValues.entrySet().iterator().next().setValue(protection));
        report("null uri", () -> new DomainLoadStoreParameter(null, source));
        report("null map", () -> new DomainLoadStoreParameter(uri, null));
        report("null both", () -> new DomainLoadStoreParameter(null, null));
        System.out.println("final=" + Modifier.isFinal(DomainLoadStoreParameter.class.getModifiers()));
        System.out.println("generic=" + DomainLoadStoreParameter.class.getMethod("getProtectionParams")
                .getGenericReturnType().getTypeName());
        System.out.println("constructor=" + DomainLoadStoreParameter.class.getConstructor(URI.class, Map.class)
                .getGenericParameterTypes()[1].getTypeName());
    }

    private static void report(String action, Runnable test) {
        try {
            test.run();
            System.out.println(action + "=ok");
        } catch (RuntimeException error) {
            System.out.println(action + "=" + error.getClass().getSimpleName() + "|" + error.getMessage());
        }
    }
}
