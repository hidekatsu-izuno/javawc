import jakarta.ws.rs.core.CacheControl;
import jakarta.ws.rs.core.Response;

public class RestCacheProbe {
    static void inspect(CacheControl policy) {
        System.out.println(policy.isPrivate() + ":" + policy.isNoCache() + ":" + policy.isNoStore()
                + ":" + policy.isNoTransform() + ":" + policy.isMustRevalidate() + ":" + policy.isProxyRevalidate());
        System.out.println(policy.getMaxAge() + ":" + policy.getSMaxAge() + ":"
                + policy.getPrivateFields() + ":" + policy.getNoCacheFields());
        System.out.println(policy.getCacheExtension().get("custom"));
    }

    public static void main(String[] args) {
        CacheControl a = new CacheControl();
        inspect(a);
        System.out.println(a.equals(new CacheControl()) + ":" + a.hashCode());
        a.setNoTransform(false);
        a.setPrivate(true);
        a.setNoStore(true);
        a.setNoCache(true);
        a.setMaxAge(60);
        a.setSMaxAge(120);
        a.setMustRevalidate(true);
        a.setProxyRevalidate(true);
        a.getNoCacheFields().add("X-User");
        a.getPrivateFields().add("X-Secret");
        a.getCacheExtension().put("custom", "two words");
        inspect(a);
        CacheControl b = CacheControl.valueOf("private=\"X-Secret\",no-cache=\"X-User\","
                + "no-store,must-revalidate,proxy-revalidate,max-age=60,s-maxage=120,custom=\"two words\"");
        inspect(b);
        System.out.println(a.equals(b) + ":" + (a.hashCode() == b.hashCode()));
        b.getNoCacheFields().clear();
        System.out.println(a.equals(b));
        Response response = Response.ok().cacheControl(a).build();
        inspect(CacheControl.valueOf(response.getHeaderString("Cache-Control")));
        System.out.println(Response.ok().cacheControl(a).cacheControl(null).build().getHeaderString("Cache-Control") == null);
    }
}
