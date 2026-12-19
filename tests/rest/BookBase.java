package example;

import jakarta.ws.rs.*;

public abstract class BookBase {
    @POST @Path("inherited/publish") @Consumes("text/plain")
    public abstract String publish(@HeaderParam("X-Editor") String editor, String text);

    public abstract String prefix();

    @GET @Path("parent/{id}")
    public String parent(@PathParam("id") int id) {
        return prefix() + ":" + id;
    }

    @GET @Path("previous/edition")
    public String edition() { return "previous"; }

    @GET @Path("inherited/summary")
    public abstract CharSequence summary();

    public interface Generic<T> {
        @GET @Path("inherited/find")
        T find(@QueryParam("code") @DefaultValue("all") T code);
    }

    public interface Defaults {
        String prefix();

        @GET @Path("inherited/default")
        default String label(@HeaderParam("X-Label") @DefaultValue("none") String value) {
            return prefix() + ":" + value;
        }
    }
}
