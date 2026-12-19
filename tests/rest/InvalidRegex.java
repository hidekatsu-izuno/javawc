package example;

import jakarta.ws.rs.GET;
import jakarta.ws.rs.Path;

@Path("invalid-regex")
public class InvalidRegex {
    @GET @Path("{value:(a+}")
    public String invalid() { return "unreachable"; }
}
