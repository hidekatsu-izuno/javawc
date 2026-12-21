import jakarta.ws.rs.Path;
import jakarta.ws.rs.SeBootstrap;
import jakarta.ws.rs.core.UriBuilder;
import java.net.URI;
import java.util.Map;

public class RestUriProbe {
    @Path("v1") public static class Resource {
        @Path("items/{id}") public void item() {}
    }

    public static void main(String[] args) throws Exception {
        UriBuilder root = UriBuilder.fromUri(URI.create("http://example.org/original"))
            .scheme("https").port(8443).replacePath("api").path("orders/{id}");
        System.out.println(root.toTemplate());
        UriBuilder clone = root.clone().queryParam("filter", "a b", "c&d").fragment("part one");
        System.out.println(clone.build("A/B"));
        System.out.println(root.buildFromMap(Map.of("id", 27)));
        System.out.println(root.buildFromEncoded("a%20b"));
        System.out.println(root.build(new Object[]{"a/b"}, false));
        System.out.println(root.clone().resolveTemplate("id", "done").toTemplate());
        System.out.println(root.clone().segment("a/b", "x y").build("first"));
        System.out.println(UriBuilder.fromPath("/data").matrixParam("one", 1, 2).replaceMatrixParam("one", 3)
            .queryParam("old", 1).replaceQueryParam("old", "new").build());
        System.out.println(UriBuilder.fromPath("{id}/{id}").build("x"));
        System.out.println(UriBuilder.fromPath("a/{n: [0-9]{2}}").build("42"));
        try {
            root.build();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("missing");
        }
        System.out.println(UriBuilder.fromResource(Resource.class).path(Resource.class, "item").build(123));
        System.out.println(UriBuilder.fromMethod(Resource.class, "item").build("b"));
        SeBootstrap.Configuration config = name -> switch (name) {
            case SeBootstrap.Configuration.PROTOCOL -> "HTTPS";
            case SeBootstrap.Configuration.HOST -> "example.org";
            case SeBootstrap.Configuration.PORT -> 8443;
            case SeBootstrap.Configuration.ROOT_PATH -> "/base";
            default -> null;
        };
        System.out.println(config.baseUri());
        System.out.println(config.baseUriBuilder().path("data").build());
    }
}
