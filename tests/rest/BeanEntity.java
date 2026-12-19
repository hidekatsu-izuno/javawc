package example;

import jakarta.ws.rs.*;

@Path("bean-entity")
public class BeanEntity {
    @POST public String submit(@BeanParam Books.Envelope data, String body) {
        return body;
    }
}
