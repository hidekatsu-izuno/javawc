package example;

import jakarta.ws.rs.*;

@Path("ambiguous")
public class Ambiguous {
    @POST @Consumes({"text/plain", "application/json"}) @Produces({"text/plain", "text/html"})
    public String first(String input) { return input; }

    @POST @Consumes({"APPLICATION/JSON", "text/plain"}) @Produces({"text/html", "text/plain"})
    public String second(String input) { return input; }
}
