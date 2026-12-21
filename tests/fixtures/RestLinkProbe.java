import jakarta.ws.rs.core.Link;
import jakarta.ws.rs.core.Response;
import jakarta.ws.rs.core.UriBuilder;
import java.net.URI;

public class RestLinkProbe {
    public static void main(String[] args) {
        Link.Builder builder = Link.fromUri("https://example.org/items/{id}")
                .rel("next").title("Page").type("text/plain").param("lang", "en");
        Link first = builder.build(12);
        System.out.println(first.getUri() + ":" + first.getRel() + ":" + first.getTitle()
                + ":" + first.getType() + ":" + first.getParams().get("lang"));
        builder.title("Updated");
        System.out.println(first.getTitle() + ":" + builder.build(13).getTitle());
        try {
            first.getParams().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        Link copy = Link.fromLink(first).param("mode", "compact").build();
        System.out.println(first.getParams().containsKey("mode") + ":" + copy.getParams().get("mode"));
        if (args.length > 0 && !"A; B".equals(Link.valueOf("<https://example.org/a>; title=\"A; B\"").getTitle())) {
            throw new AssertionError("quoted semicolon");
        }
        Link parsed = Link.valueOf("<https://example.org/a>; rel=\"next alternate\"; title=\"A B\"");
        System.out.println(parsed.getUri() + ":" + parsed.getRels() + ":" + parsed.getTitle());
        System.out.println(Link.valueOf(parsed.toString()).getTitle());
        System.out.println(parsed.getUriBuilder().path("b").build());
        URI root = URI.create("https://example.org/api/");
        Link.Builder relative = Link.fromPath("items/{id}").baseUri(root).rel("self");
        System.out.println(relative.build(42).getUri());
        System.out.println(relative.buildRelativized(root, 42).getUri());
        UriBuilder uri = UriBuilder.fromUri(root).path("last");
        System.out.println(Link.fromUriBuilder(uri).build().getUri());
        System.out.println(Link.fromUri(root).rel("self").build().toString());
        Response response = Response.ok().links(first).link(root, "self").build();
        System.out.println(response.getLinks().size() + ":" + response.hasLink("self") + ":" + response.hasLink("prev"));
        System.out.println(response.getLink("next").getUri() + ":" + response.getLinkBuilder("self").build().getUri());
        System.out.println(response.getLinkBuilder("prev") == null);
        try {
            Link.valueOf("not a link");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid");
        }
    }
}
