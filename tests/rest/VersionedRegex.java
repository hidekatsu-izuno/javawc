package example;

import jakarta.ws.rs.GET;
import jakarta.ws.rs.Path;

@Path("versioned-regex")
public class VersionedRegex {
    @GET @Path("{value:\\p{IsEmoji}+}")
    public String emoji() { return "emoji"; }
}
