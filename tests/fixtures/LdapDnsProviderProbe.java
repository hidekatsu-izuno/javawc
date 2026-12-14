import java.util.*;
import javax.naming.NamingException;
import javax.naming.ldap.spi.*;

public class LdapDnsProviderProbe {
    static class Local extends LdapDnsProvider {
        @Override public Optional<LdapDnsProviderResult> lookupEndpoints(String url, Map<?,?> env)
                throws NamingException {
            if (url.isEmpty()) throw new NamingException("empty");
            if (!env.containsKey("domain")) return Optional.empty();
            return Optional.of(new LdapDnsProviderResult((String) env.get("domain"), List.of(url)));
        }
    }
    public static void main(String[] args) throws NamingException {
        List<String> entries = new ArrayList<>(List.of("first", "second", "first"));
        LdapDnsProviderResult result = new LdapDnsProviderResult(null, entries);
        entries.clear();
        System.out.println(result.getDomainName().isEmpty());
        System.out.println(result.getEndpoints());
        try { result.getEndpoints().add("extra"); }
        catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        try { new LdapDnsProviderResult("domain", null); }
        catch (NullPointerException ex) { System.out.println("null list"); }
        entries.add(null);
        try { new LdapDnsProviderResult("domain", entries); }
        catch (NullPointerException ex) { System.out.println("null element"); }
        LdapDnsProvider provider = new Local();
        System.out.println(provider.lookupEndpoints("local", Map.of()).isPresent());
        result = provider.lookupEndpoints("local", Map.of("domain", "example")).get();
        System.out.println(result.getDomainName() + " " + result.getEndpoints().get(0));
        try { provider.lookupEndpoints("", Map.of()); }
        catch (NamingException ex) { System.out.println(ex.getMessage()); }
    }
}
