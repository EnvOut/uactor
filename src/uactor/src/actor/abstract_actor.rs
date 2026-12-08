use crate::actor::context::ActorContext;
use crate::actor::message::Message;
use crate::actor::select::{ActorSelect, SelectError, SelectResult};
use std::future::Future;

pub trait State: std::any::Any + Send + 'static {}
impl<T: std::any::Any + Send + 'static> State for T {}

use crate::dependency_injection::Inject;

/// Core trait for defining an actor. Specifies the context, route message, injection, and state types.
#[allow(unused_variables)]
pub trait Actor: Sized + Unpin + 'static {
    /// Actor execution context type
    type Context: ActorContext + Send;

    type RouteMessage: Message + Send;

    type Inject: Inject + Sized;

    type State: Send + Sync + Clone;

    fn on_start(
        &mut self,
        inject: &mut Self::Inject,
        ctx: &mut Self::Context,
    ) -> impl Future<Output = ()> + Send {
        async {}
    }

    fn select_message<S>(
        &mut self,
        ctx: &mut Self::Context,
        aggregator: &mut S,
    ) -> impl Future<Output = SelectResult<Self>> + Send
    where
        S: ActorSelect<Self> + Send + 'static,
        Self: Send,
    {
        aggregator.select()
    }

    #[inline]
    fn on_select_error(
        &mut self,
        err: SelectError,
        ctx: &mut Self::Context,
    ) -> impl Future<Output = ()> + Send {
        tracing::error!("Received error on datasource select: {:?}", err);
        ctx.kill();
        async {}
    }

    fn on_error(
        &mut self,
        ctx: &mut Self::Context,
        error: HandleError,
    ) -> impl Future<Output = ()> + Send {
        async move {
            tracing::error!("Actor error: {:?}", error);
        }
    }

    #[inline]
    fn on_die(
        self,
        ctx: &mut Self::Context,
        state: &Self::State,
    ) -> impl Future<Output = ()> + Send {
        async {}
    }
}

/// Handles a specific message type for an actor.
///
/// Can be implemented manually, generated via `#[uactor::actor]` + `#[uactor::handler]`,
/// or generated from service-style methods via `#[uactor::service]`:
///
/// ```ignore
/// #[uactor::actor]
/// impl MyActor {
///     #[uactor::handler]
///     async fn handle_ping(&mut self, msg: PingMsg, ctx: &mut Context) -> HandleResult {
///         // `ctx`, `state` are optional; other params are inject fields
///         Ok(())
///     }
/// }
/// ```
pub trait Handler<M>
where
    Self: Actor,
    M: Message,
{
    /// This method is called for every message received by this actor.
    fn handle(
        &mut self,
        inject: &mut Self::Inject,
        msg: M,
        ctx: &mut Self::Context,
        state: &Self::State,
    ) -> impl Future<Output = HandleResult> + Send;
}

pub type HandleError = Box<dyn std::error::Error + Send + Sync>;

pub type HandleResult = Result<(), HandleError>;

#[cfg(not(feature = "async_sender"))]
pub trait MessageSender<M>
where
    M: Message,
{
    fn send(&self, msg: M) -> crate::data::data_publisher::DataPublisherResult;
    fn ask<A>(
        &self,
        f: impl FnOnce(tokio::sync::oneshot::Sender<A>) -> M,
    ) -> impl Future<Output = Result<A, crate::data::data_publisher::DataPublisherErrors>>;
}

#[cfg(feature = "async_sender")]
pub trait MessageSender<M>
where
    M: Message,
{
    fn send(
        &self,
        msg: M,
    ) -> impl std::future::Future<Output = crate::data::data_publisher::DataPublisherResult> + Send;
    fn ask<A>(
        &self,
        f: impl FnOnce(tokio::sync::oneshot::Sender<A>) -> M,
    ) -> impl std::future::Future<
        Output = Result<A, crate::data::data_publisher::DataPublisherErrors>,
    > + Send;
}
