package example;

import jakarta.ws.rs.*;

@Path("invalid-form")
public class InvalidForm {
    @POST
    public String read(@FormParam("name") String name, String body) {
        return name + body;
    }
}
