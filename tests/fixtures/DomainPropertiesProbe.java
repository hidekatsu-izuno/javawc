import java.net.URI;
import java.security.DomainLoadStoreParameter;
import java.security.KeyStore;
import java.util.Collections;

public class DomainPropertiesProbe {
    public static void main(String[] args) throws Exception {
        System.setProperty("store.suffix", "12");
        KeyStore store = KeyStore.getInstance("DKS");
        store.load(new DomainLoadStoreParameter(URI.create(args[0]), Collections.emptyMap()));
        System.out.println(store.size());
    }
}
