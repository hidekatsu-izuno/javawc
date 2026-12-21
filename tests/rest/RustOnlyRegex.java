package example;

import jakarta.ws.rs.GET;
import jakarta.ws.rs.Path;

@Path("rust-only")
public class RustOnlyRegex {
    @GET @Path("{value:(?P<name>a+)}")
    public String invalid() { return "unreachable"; }
}
