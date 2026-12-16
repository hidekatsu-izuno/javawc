package example;

import jakarta.ws.rs.*;

@Path("invalid-parameter")
public class InvalidParameter {
    @GET
    public String read(@QueryParam("value") InvalidParameter input) {
        return "unexpected";
    }
}
