use std::{
    collections::HashMap,
    net::{SocketAddr, TcpStream},
};

use crate::text_protocal::types::{
    AfterState, ClientEvents, ClientStates, Either, Errors, EventEmmiterClient,
    EventEmmiterServer as EventEmmiter, ServerEventListener, ServerEvents, Toggle,
};

#[allow(unused)]
pub struct ServerEventEmmiter {
    listeners: HashMap<ServerEvents, Vec<ServerEventListener>>,
    on_error: Option<Box<dyn FnMut(Errors, &mut TcpStream, &Either, &mut SocketAddr)>>,
    on_event: Option<Box<dyn FnMut(ServerEvents, &mut TcpStream, &Either, &mut SocketAddr)>>,
}

impl EventEmmiter<ServerEvents, Errors> for ServerEventEmmiter {
    fn on(
        &mut self,
        event: ServerEvents,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
    ) -> &mut Self {
        // self.listeners
        //     .push((event, Box::new(call), String::from("SELF"), Toggle::A, true));

        self.listeners.entry(event).or_insert(Vec::new()).push((
            Box::new(call),
            String::from("SELF"),
            Toggle::A,
            true,
        ));
        self
    }
    fn once(
        &mut self,
        event: ServerEvents,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
    ) -> &mut Self {
        self.listeners.entry(event).or_insert(Vec::new()).push((
            Box::new(call),
            String::from("SELF"),
            Toggle::B,
            true,
        ));
        self
    }

    /// Emmits an event returning a bool indicating wether all listeners are fine with the progression of the event.
    /// If there are not listeners to consume the ent this func will return false.
    fn emit<'a>(
        &mut self,
        event: ServerEvents,
        arg: (&'a mut TcpStream, &Either, &mut SocketAddr),
    ) -> bool {
        if self.listeners.len() == 0 {
            return false;
        }
        let mut reds: Vec<usize> = Vec::new();
        let mut i: usize = 0;
        let mut agreed = true;
        for (call, _, toggle, allowed) in self.listeners.get_mut(&event).unwrap_or(&mut Vec::new())
        {
            if *allowed {
                if call(arg.0, arg.1, arg.2) == AfterState::DropSocket {
                    agreed = false;
                };
                if *toggle == Toggle::B {
                    reds.push(i);
                }
            }
            i += 1;
        }
        reds.reverse();
        match self.listeners.get_mut(&event) {
            Some(listeners) => reds.iter().for_each(|red| {
                let _ = listeners.remove(*red);
            }),
            None => (),
        };
        self.an_event(event, arg.0, &arg.1, arg.2);
        agreed
    }

    /// The id `SELF` is reserved for listeners appended without an id. using this id marks this listener as among the ones belonging to the emmiter and hence the management features that come with defining a listeners id get lost.
    /// `However` : This might be desirable behaviour if one wants to set a listener that can be deleted on get silenced by `EventEmmiter::stop()`.
    fn on_with_id(
        &mut self,
        event: ServerEvents,
        call: impl for<'a> FnMut(&'a mut TcpStream, &Either, &mut SocketAddr) -> AfterState + 'static,
        id: String,
    ) -> &mut Self {
        self.listeners.entry(event).or_insert(Vec::new()).push((
            Box::new(call),
            id,
            Toggle::A,
            true,
        ));
        self
    }
    /// will try to prevent listeners from being emited with the exception of those set by the id `SELF` which includes those set by `on` and `once` methods. listeners set with a custom id are the only ones that can be silenced as their Id can be unique.
    /// `NOTE` : listeners with the id : `SELF` can not be silenced.
    fn stop(&mut self, id: &str) -> &mut Self {
        if id != "SELF" {
            for listener in self
                .listeners
                .iter_mut()
                .flat_map(|(_, listeners)| listeners)
            {
                if listener.1 == id {
                    listener.3 = false;
                }
            }
        };
        self
    }
    /// deletes all listeners whose id was manually set, using thhe `on_with_id` method, and matches the id provided
    fn delete(&mut self, id: String) -> &mut Self {
        if !(id == "SELF") {
            self.listeners.iter_mut().for_each(|(_, listeners)| {
                listeners.retain(|horen| horen.1 != id);
            });
        }
        self
    }
    /// this function overwrites the previous listener, if any was set, thus only one on_error listener can exist at a time.
    fn on_error(
        &mut self,
        call: impl for<'a> FnMut(Errors, &'a mut TcpStream, &Either, &mut SocketAddr) + 'static,
    ) -> &mut Self {
        self.on_error = Some(Box::new(call));
        self
    }
    /// This function overwrites the previous listener, if any was set, thus only one on_event listener can exist at a time.
    fn on_event(
        &mut self,
        call: impl for<'a> FnMut(ServerEvents, &'a mut TcpStream, &Either, &mut SocketAddr) + 'static,
    ) -> &mut Self {
        self.on_event = Some(Box::new(call));
        self
    }
    fn allow(&mut self, id: &str) -> &mut Self {
        for listener in self
            .listeners
            .iter_mut()
            .flat_map(|(_, listeners)| listeners)
        {
            if listener.1 == id {
                listener.3 = true
            }
        }
        self
    }

    /// used in cases where a listener has to hear about this but not say anything.
    /// Attaches a listener that is executed when an Error occurs
    fn an_error<'life_time_a>(
        &mut self,
        err: Errors,
        stream: &'life_time_a mut TcpStream,
        either: &Either,
        socket_addr: &mut SocketAddr,
    ) -> &mut Self {
        if let Some(call) = &mut self.on_error {
            call(err, stream, either, socket_addr)
        };
        self
    }
    fn an_event<'life_time_a>(
        &mut self,
        event: ServerEvents,
        stream: &'life_time_a mut TcpStream,
        either: &Either,
        socket_addr: &mut SocketAddr,
    ) -> &mut Self {
        if let Some(call) = &mut self.on_event {
            call(event, stream, either, socket_addr);
        };
        self
    }
}

#[allow(unused)]
impl ServerEventEmmiter {
    pub fn new() -> Self {
        Self {
            listeners: HashMap::new(),
            on_error: None,
            on_event: None,
        }
    }

    pub fn has_listeners(&self) -> bool {
        self.listeners.len() > 0
    }

    /// returns a summary of listeners in store.
    /// `Toggle::A` states a listener was to only run once.
    pub fn summarize(&self) -> Vec<(&String, &Toggle, bool)> {
        self.listeners
            .iter()
            .flat_map(|(_, l)| l)
            .map(|(_, id, jd, enabled)| (id, jd, *enabled))
            .collect::<Vec<(&String, &Toggle, bool)>>()
    }
}

pub struct ClientEventEmmiter {
    listeners: HashMap<
        ClientEvents,
        Vec<(
            Box<dyn FnMut(&mut TcpStream, &mut Either) -> ClientStates>,
            Toggle,
        )>,
    >,
}

impl EventEmmiterClient for ClientEventEmmiter {
    fn on(
        &mut self,
        event: ClientEvents,
        call: impl FnMut(&mut TcpStream, &mut Either) -> ClientStates + 'static,
    ) -> &mut Self {
        self.listeners
            .entry(event)
            .or_insert(Vec::new())
            .push((Box::new(call), Toggle::A));
        self
    }
    fn once(
        &mut self,
        event: ClientEvents,
        call: impl FnMut(&mut TcpStream, &mut Either) -> ClientStates + 'static,
    ) -> &mut Self {
        self.listeners
            .entry(event)
            .or_insert(Vec::new())
            .push((Box::new(call), Toggle::B));
        self
    }

    /// returns a bool indicating wether all listeners agree with the progression of the connectio if not the connection gets dropped emiting another `ClientEvents::Disconnect` event if so .
    fn emit(&mut self, event: ClientEvents, args: (&mut TcpStream, &mut Either)) -> bool {
        let mut consensus: bool = false;
        let mut reds: Vec<usize> = Vec::new();
        let mut i: usize = 0;
        for (callin, togglin) in self.listeners.get_mut(&event).unwrap_or(&mut Vec::new()) {
            if callin(args.0, args.1) == ClientStates::DropConnection {
                consensus = false;
            }
            if *togglin == Toggle::B {
                reds.push(i);
            }

            i += 1;
        }
        if !consensus {
            self.emit(ClientEvents::Disconnect, args);
        }
        reds.reverse();
        match self.listeners.get_mut(&event) {
            Some(listeners) => reds.iter().for_each(|i| {
                let _ = listeners.remove(*i);
            }),
            None => (),
        }
        consensus
    }
}
