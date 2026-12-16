package example;

import jakarta.ws.rs.POST;
import jakarta.ws.rs.Path;

@Path("/invalid")
public class InvalidEntity {
    @POST
    public String read(String first, byte[] second) { return first; }
}
