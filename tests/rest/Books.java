package example;

import jakarta.ws.rs.*;
import jakarta.json.*;

@Path("/books")
@Produces("text/plain")
public class Books {
    private int calls;

    @POST @Path("form") @Consumes("application/x-www-form-urlencoded")
    public String form(@QueryParam("name") String query,
                       @FormParam("name") String name, @FormParam("count") @DefaultValue("1") int count,
                       @CookieParam("user") @DefaultValue("anon") String user) {
        return query + ":" + name + ":" + count + ":" + user;
    }

    @GET @Path("cookie")
    public String cookie(@CookieParam("user") String user,
                         @CookieParam("id") @DefaultValue("2") int id) {
        return user + ":" + id;
    }

    public enum Cover { PAPER, HARD }
    public enum Format {
        PRINT, DIGITAL;
        public static Format fromString(String input) {
            if ("pdf".equals(input)) return DIGITAL;
            throw new IllegalArgumentException(input);
        }
    }
    public static class Label {
        public final String text;
        public Label(String input) {
            if ("invalid".equals(input)) throw new IllegalArgumentException(input);
            text = "label-" + input;
        }
    }
    @GET @Path("label/{input}")
    public String label(@PathParam("input") Label label) { return label.text; }

    public static class Author {
        public final String name;
        private Author(String input) {
            name = "ctor-" + input;
        }
        public static Author valueOf(String input) { return new Author("factory-" + input); }
    }
    public static class Shelf {
        public final String id;
        private Shelf(String id) { this.id = id; }
        public static Shelf valueOf(String input) { return new Shelf("value-" + input); }
        public static Shelf fromString(String input) { return new Shelf("from-" + input); }
    }
    public static class Edition {
        public final int number;
        private Edition(int number) { this.number = number; }
        public static Edition fromString(String input) {
            return new Edition(Integer.parseInt(input));
        }
    }

    @GET @Path("uuid/{value}")
    public String uuid(@PathParam("value") java.util.UUID id) { return id.toString(); }

    @GET @Path("custom/{author}")
    public String custom(@PathParam("author") Author author,
                         @QueryParam("shelf") Shelf shelf, @QueryParam("cover") @DefaultValue("PAPER") Cover cover,
                         @QueryParam("format") Format format,
                         @HeaderParam("X-Edition") @DefaultValue("2") Edition edition) {
        return author.name + ":" + (shelf == null ? "missing" : shelf.id)
            + ":" + cover + ":" + format + ":" + edition.number;
    }

    @GET
    public String list(@QueryParam("q") @DefaultValue("all") String query) {
        return query + ":" + ++calls;
    }

    @GET @Path("/{id}")
    public String read(@PathParam("id") String id,
                       @HeaderParam("X-Reader") @DefaultValue("guest") String user,
                       @QueryParam("page") @DefaultValue("1") String page) {
        return id + "/" + user + "/" + page;
    }

    @POST @Path("/{id}")
    public String edit(@PathParam("id") String id) {
        return "edit " + id;
    }

    @DELETE @Path("/{id}")
    public void remove(@PathParam("id") String id) {}

    @PUT @Path("/{id}") @Consumes({"text/*", "application/json"})
    public String update(@PathParam("id") String id, @QueryParam("mode") String mode, String body) {
        return id + ":" + mode + ":" + body;
    }

    @POST @Path("echo")
    public String echo(String body) { return "[" + body + "]"; }

    @POST @Path("binary") @Consumes("application/octet-stream") @Produces("application/octet-stream")
    public byte[] binary(byte[] bytes) { return bytes; }

    @POST @Path("json") @Consumes("application/json") @Produces("application/json")
    public JsonObject json(JsonObject book) {
        return Json.createObjectBuilder().add("title", book.getString("title"))
                .add("next", book.getInt("page") + 1).build();
    }

    @POST @Path("array") @Consumes("application/json") @Produces("application/json")
    public JsonArray array(JsonArray books) {
        return Json.createArrayBuilder().add(books.get(1)).add(books.get(0)).build();
    }

    @POST @Path("structure") @Consumes("application/json") @Produces("application/json")
    public JsonStructure structure(JsonStructure input) { return input; }

    @POST @Path("value") @Consumes("application/json") @Produces("application/json")
    public JsonValue scalar(JsonValue input) { return input; }

    @GET @Path("numbers/{id}")
    public String numbers(@PathParam("id") long id, @QueryParam("page") int page,
                          @QueryParam("visible") boolean visible,
                          @HeaderParam("X-Count") @DefaultValue("17") short count,
                          @QueryParam("small") Byte small, @HeaderParam("X-Id") Long other) {
        return id + ":" + page + ":" + visible + ":" + count + ":" + small + ":" + other;
    }

    @POST @Path("mixed")
    public String mixed(@QueryParam("b") byte b, @HeaderParam("X-Flag") Boolean flag,
                        @QueryParam("s") Short s, @QueryParam("d") Double d,
                        @QueryParam("f") Float f, String text) {
        return b + ":" + flag + ":" + s + ":" + d + ":" + f + ":" + text;
    }

    @GET @Path("decimal")
    public String decimal(@QueryParam("ratio") double ratio, @QueryParam("fraction") float fraction,
                          @QueryParam("limit") @DefaultValue("23") Integer limit,
                          @QueryParam("letter") char letter, @QueryParam("opt") Character opt) {
        return ratio + ":" + fraction + ":" + limit + ":" + (int) letter + ":" + opt;
    }

    @GET @Path("format") @Produces("application/json")
    public JsonObject asJson() { return Json.createObjectBuilder().add("format", "json").build(); }

    @GET @Path("format") @Produces("text/plain")
    public String asText() { return "plain"; }

    @POST @Path("convert") @Consumes("text/*") @Produces("text/plain")
    public String generic(String input) { return "generic:" + input; }

    @POST @Path("convert") @Consumes("text/plain") @Produces("text/plain")
    public String exact(String input) { return "exact:" + input; }

    @POST @Path("convert") @Consumes("text/plain") @Produces("application/json")
    public JsonObject convert(String input) {
        return Json.createObjectBuilder().add("converted", input).build();
    }

    @POST @Path("convert") @Consumes("application/json") @Produces("text/plain")
    public String convert(JsonObject input) { return "json:" + input.getString("title"); }

    private static int selections;

    @GET @Path("choice") @Produces({"text/plain", "application/json", "text/html"})
    public String choice() {
        return Integer.toString(++selections);
    }

    @GET @Path("weighted") @Produces({"text/plain;qs=0.4", "application/json;qs=0.9"})
    public String weighted() { return "42"; }

    @GET @Path("wildcard") @Produces("text/*")
    public String wildcard() { return "text"; }

    @GET @Path("missing")
    public String empty() { return null; }
}
